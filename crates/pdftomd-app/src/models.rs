//! Model packs in the app: what is installed, the download dialog's state,
//! and the background download.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_core::LogLevel;
use pdftomd_ocr::catalog::{self, Pack};
use pdftomd_ocr::{Acceleration, OcrEngine, gpu_name};

use crate::app::Workspace;

/// Shared between the UI and conversion threads; models load on first use.
pub type SharedEngine = Arc<Mutex<OcrEngine>>;

#[derive(Debug, Clone, PartialEq)]
pub enum PackState {
    Installed,
    /// Not installed; `selected` when the user wants it downloaded.
    Missing {
        selected: bool,
    },
    Waiting,
    Downloading {
        downloaded: u64,
        total: u64,
    },
    Failed(String),
}

/// Why the dialog was opened.
#[derive(Debug, Clone)]
pub enum DialogReason {
    /// The user opened it to manage models.
    Manage,
    /// A conversion needs OCR: `pages` scanned pages in `file`.
    ScannedPages { file: String, pages: usize },
    /// OCR mode is "Always".
    OcrAlways,
}

pub struct ModelsDialog {
    pub visible: bool,
    pub reason: DialogReason,
    pub packs: Vec<(Pack, PackState)>,
    /// Start the conversion when the download finishes (or is skipped).
    pub then_convert: bool,
    pub downloading: bool,
    pub cancel: Arc<AtomicBool>,
    pub started: Option<Instant>,
}

impl ModelsDialog {
    pub fn total_selected(&self) -> u64 {
        self.packs
            .iter()
            .filter(|(_, s)| matches!(s, PackState::Missing { selected: true }))
            .map(|(p, _)| catalog::pack_info(*p).size())
            .sum()
    }

    /// `(downloaded, total)` over the packs in this download.
    pub fn overall(&self) -> (u64, u64) {
        let mut done = 0;
        let mut total = 0;
        for (pack, state) in &self.packs {
            let size = catalog::pack_info(*pack).size();
            match state {
                PackState::Waiting => total += size,
                PackState::Downloading { downloaded, total: t } => {
                    done += downloaded;
                    total += t;
                }
                _ => {}
            }
        }
        (done, total)
    }
}

pub struct Models {
    pub dir: PathBuf,
    pub engine: SharedEngine,
    pub installed: HashSet<Pack>,
    pub dialog: Option<ModelsDialog>,
    /// The user allows the GPU.
    pub use_gpu: bool,
    /// Where the models ran in the last conversion, e.g. "GPU (NVIDIA …)".
    pub last_device: Option<String>,
}

impl Models {
    pub fn new(use_gpu: bool) -> Self {
        let dir = catalog::models_dir();
        let installed = catalog::installed_packs(&dir).into_iter().collect();
        let engine = Arc::new(Mutex::new(OcrEngine::new(&dir)));
        Self { dir, engine, installed, dialog: None, use_gpu, last_device: None }
    }

    pub fn has(&self, pack: Pack) -> bool {
        self.installed.contains(&pack)
    }

    pub fn acceleration(&self) -> Acceleration {
        if self.use_gpu { Acceleration::Auto } else { Acceleration::CpuOnly }
    }

    /// The device models will use: the last one seen, else the expected one.
    pub fn device_label(&self) -> String {
        if let Some(device) = &self.last_device {
            return device.clone();
        }
        match (self.use_gpu, gpu_name()) {
            (true, Some(name)) => format!("GPU ({name})"),
            _ => "CPU".into(),
        }
    }

    pub fn status_label(&self) -> String {
        if self.has(Pack::Text) {
            format!("OCR: PP-OCRv6 small · {}", self.device_label())
        } else {
            "OCR: models not installed".into()
        }
    }
}

enum DownloadEvent {
    Progress { pack: Pack, downloaded: u64, total: u64 },
    Installed(Pack),
    Failed(Pack, String),
    Finished { cancelled: bool },
}

impl Workspace {
    /// Opens the models dialog; required text models are preselected.
    pub fn open_models_dialog(&mut self, reason: DialogReason, then_convert: bool, cx: &mut Context<Self>) {
        if self.models.dialog.as_ref().is_some_and(|d| d.downloading) {
            if let Some(d) = self.models.dialog.as_mut() {
                d.visible = true;
            }
            cx.notify();
            return;
        }
        let packs = Pack::ALL
            .into_iter()
            .map(|p| {
                let state = if self.models.has(p) {
                    PackState::Installed
                } else {
                    PackState::Missing { selected: p == Pack::Text || matches!(reason, DialogReason::Manage) }
                };
                (p, state)
            })
            .collect();
        self.models.dialog = Some(ModelsDialog {
            visible: true,
            reason,
            packs,
            then_convert,
            downloading: false,
            cancel: Arc::new(AtomicBool::new(false)),
            started: None,
        });
        cx.notify();
    }

    pub fn toggle_pack(&mut self, pack: Pack, cx: &mut Context<Self>) {
        if let Some(dialog) = self.models.dialog.as_mut() {
            for (p, state) in dialog.packs.iter_mut() {
                if *p == pack
                    && let PackState::Missing { selected } = state
                {
                    *selected = !*selected;
                }
            }
        }
        cx.notify();
    }

    /// "Not now": closes the dialog and, if a conversion was waiting, converts without OCR.
    pub fn skip_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let then_convert = self.models.dialog.take().is_some_and(|d| d.then_convert);
        if then_convert {
            self.start_conversion_now(window, cx);
        }
        cx.notify();
    }

    /// Turns GPU acceleration on or off; saved for next time.
    pub fn toggle_gpu(&mut self, cx: &mut Context<Self>) {
        self.models.use_gpu = !self.models.use_gpu;
        self.models.last_device = None;
        self.store.use_gpu = Some(self.models.use_gpu);
        self.store.save();
        let label = if self.models.use_gpu {
            match gpu_name() {
                Some(name) => format!("OCR will use the GPU: {name}"),
                None => "No compatible GPU found; OCR uses the CPU".to_string(),
            }
        } else {
            "OCR will use the CPU".to_string()
        };
        self.push_log(LogLevel::Info, label);
        cx.notify();
    }

    pub fn hide_models_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.models.dialog.as_mut() {
            d.visible = false;
        }
        cx.notify();
    }

    pub fn cancel_download(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.models.dialog.as_ref() {
            d.cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    pub fn start_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self.models.dir.clone();
        let Some(dialog) = self.models.dialog.as_mut() else { return };
        let packs: Vec<Pack> = dialog
            .packs
            .iter_mut()
            .filter_map(|(p, s)| {
                matches!(s, PackState::Missing { selected: true } | PackState::Failed(_)).then(|| {
                    *s = PackState::Waiting;
                    *p
                })
            })
            .collect();
        if packs.is_empty() {
            self.skip_models(window, cx);
            return;
        }
        dialog.downloading = true;
        dialog.started = Some(Instant::now());
        let cancel = dialog.cancel.clone();
        let names: Vec<&str> = packs.iter().map(|p| catalog::pack_info(*p).title).collect();
        self.push_log(LogLevel::Info, format!("Downloading models: {}", names.join(", ")));

        let (tx, mut rx) = mpsc::unbounded::<DownloadEvent>();
        std::thread::Builder::new()
            .name("model-download".into())
            .spawn(move || {
                for pack in packs {
                    let progress_tx = tx.clone();
                    let result = pdftomd_ocr::download::download_pack(&dir, pack, &cancel, |p| {
                        let _ = progress_tx.unbounded_send(DownloadEvent::Progress {
                            pack: p.pack,
                            downloaded: p.downloaded,
                            total: p.total,
                        });
                    });
                    match result {
                        Ok(()) => {
                            let _ = tx.unbounded_send(DownloadEvent::Installed(pack));
                        }
                        Err(err) => {
                            let _ = tx.unbounded_send(DownloadEvent::Failed(pack, format!("{err:#}")));
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                        }
                    }
                }
                let _ = tx.unbounded_send(DownloadEvent::Finished { cancelled: cancel.load(Ordering::Relaxed) });
            })
            .expect("spawn download thread");

        cx.spawn_in(window, async move |this, cx| {
            let mut last_paint = Instant::now();
            while let Some(event) = rx.next().await {
                let finished = matches!(event, DownloadEvent::Finished { .. });
                let throttle = matches!(event, DownloadEvent::Progress { .. });
                let ok = this
                    .update_in(cx, |this, window, cx| {
                        this.on_download_event(event, window, cx);
                        if !throttle || last_paint.elapsed().as_millis() > 100 {
                            last_paint = Instant::now();
                            cx.notify();
                        }
                    })
                    .is_ok();
                if finished || !ok {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn on_download_event(&mut self, event: DownloadEvent, window: &mut Window, cx: &mut Context<Self>) {
        let set = |this: &mut Self, pack: Pack, state: PackState| {
            if let Some(d) = this.models.dialog.as_mut()
                && let Some((_, s)) = d.packs.iter_mut().find(|(p, _)| *p == pack)
            {
                *s = state;
            }
        };
        match event {
            DownloadEvent::Progress { pack, downloaded, total } => {
                set(self, pack, PackState::Downloading { downloaded, total })
            }
            DownloadEvent::Installed(pack) => {
                set(self, pack, PackState::Installed);
                // The engine re-checks installed packs when the next conversion
                // starts; locking it here could wait on a running conversion.
                self.models.installed.insert(pack);
                self.push_log(LogLevel::Info, format!("Installed {}", catalog::pack_info(pack).title));
            }
            DownloadEvent::Failed(pack, message) => {
                set(self, pack, PackState::Failed(message.clone()));
                self.push_log(
                    LogLevel::Error,
                    format!("Could not download {}: {message}", catalog::pack_info(pack).title),
                );
            }
            DownloadEvent::Finished { cancelled } => {
                let Some(dialog) = self.models.dialog.as_mut() else { return };
                dialog.downloading = false;
                let failed = dialog.packs.iter().any(|(_, s)| matches!(s, PackState::Failed(_)));
                if cancelled {
                    self.push_log(LogLevel::Warning, "Model download cancelled");
                    self.models.dialog = None;
                } else if !failed {
                    let then_convert = dialog.then_convert;
                    self.models.dialog = None;
                    if then_convert {
                        self.start_conversion_now(window, cx);
                    }
                } else {
                    // Keep the dialog open so the error is visible.
                    dialog.visible = true;
                    for (_, s) in dialog.packs.iter_mut() {
                        if matches!(s, PackState::Failed(_)) {
                            continue;
                        }
                        if matches!(s, PackState::Waiting | PackState::Downloading { .. }) {
                            *s = PackState::Missing { selected: true };
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use super::{DialogReason, ModelsDialog, Pack, PackState, catalog};

    fn dialog(packs: Vec<(Pack, PackState)>) -> ModelsDialog {
        ModelsDialog {
            visible: true,
            reason: DialogReason::Manage,
            packs,
            then_convert: false,
            downloading: false,
            cancel: Arc::new(AtomicBool::new(false)),
            started: None,
        }
    }

    #[test]
    fn selected_size_counts_only_chosen_missing_packs() {
        let d = dialog(vec![
            (Pack::Text, PackState::Missing { selected: true }),
            (Pack::Layout, PackState::Missing { selected: false }),
            (Pack::Math, PackState::Installed),
        ]);
        assert_eq!(d.total_selected(), catalog::pack_info(Pack::Text).size());
    }

    #[test]
    fn overall_progress_spans_waiting_and_active_packs() {
        let text = catalog::pack_info(Pack::Text).size();
        let layout = catalog::pack_info(Pack::Layout).size();
        let d = dialog(vec![
            (Pack::Text, PackState::Downloading { downloaded: 10, total: text }),
            (Pack::Layout, PackState::Waiting),
            (Pack::Math, PackState::Installed),
        ]);
        assert_eq!(d.overall(), (10, text + layout));
    }
}
