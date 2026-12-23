//! Page rendering for the viewer, on a dedicated thread that keeps the
//! document open between requests.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

use crate::model::ConvertError;
use crate::pdfium_lib::{open_document, pdfium};

/// Basic facts about an opened document.
#[derive(Debug, Clone)]
pub struct DocumentInfo {
    pub page_count: u32,
    /// Page sizes in points, `(width, height)`.
    pub page_sizes: Vec<(f32, f32)>,
}

/// A rendered page as RGBA pixels.
pub struct RenderedPage {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct Job {
    index: u32,
    width: u32,
    reply: Sender<Result<RenderedPage>>,
}

/// Renders pages of one document on a background thread.
///
/// Dropping the renderer closes the document and ends the thread.
pub struct PageRenderer {
    jobs: Sender<Job>,
}

impl PageRenderer {
    pub fn open(path: PathBuf, password: Option<String>) -> Result<(Self, DocumentInfo), ConvertError> {
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<DocumentInfo, ConvertError>>();

        thread::Builder::new()
            .name("pdf-render".into())
            .spawn(move || {
                let pdfium = match pdfium() {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.into()));
                        return;
                    }
                };
                let document = match open_document(&pdfium, &path, password.as_deref()) {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let info = DocumentInfo {
                    page_count: document.pages().len() as u32,
                    page_sizes: document
                        .pages()
                        .page_sizes()
                        .unwrap_or_default()
                        .iter()
                        .map(|r| (r.width().value, r.height().value))
                        .collect(),
                };
                let _ = ready_tx.send(Ok(info));
                serve(&document, job_rx);
            })
            .map_err(|e| ConvertError::Other(e.into()))?;

        let info = ready_rx.recv().map_err(|_| ConvertError::Other(anyhow!("render thread stopped")))??;
        Ok((Self { jobs }, info))
    }

    /// Queues a render of page `index` (0-based) at `width` pixels wide.
    pub fn render(&self, index: u32, width: u32) -> Receiver<Result<RenderedPage>> {
        let (reply, rx) = mpsc::channel();
        if let Err(mpsc::SendError(job)) = self.jobs.send(Job { index, width, reply }) {
            let _ = job.reply.send(Err(anyhow!("render thread stopped")));
        }
        rx
    }
}

fn serve(document: &PdfDocument, jobs: Receiver<Job>) {
    while let Ok(job) = jobs.recv() {
        let result = render_page(document, job.index, job.width);
        let _ = job.reply.send(result);
    }
}

fn render_page(document: &PdfDocument, index: u32, width: u32) -> Result<RenderedPage> {
    let page = document.pages().get(index as _).map_err(|e| anyhow!("{e:?}"))?;
    let config = PdfRenderConfig::new().set_target_width(width as Pixels).render_form_data(true);
    let bitmap = page.render_with_config(&config).map_err(|e| anyhow!("{e:?}"))?;
    let rgba = bitmap.as_rgba_bytes();
    Ok(RenderedPage { index, width: bitmap.width() as u32, height: bitmap.height() as u32, rgba })
}
