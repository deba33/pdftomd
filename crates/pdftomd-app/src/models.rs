//! Model packs in the app: what is installed, per-pack downloads started
//! from Settings, and the notice shown when a conversion needs OCR models.

use std::collections::HashMap;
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
use pdftomd_ocr::{Language, LanguageSupport};

use crate::app::Workspace;

/// Shared between the UI and conversion threads; models load on first use.
pub type SharedEngine = Arc<Mutex<OcrEngine>>;

#[derive(Debug, Clone)]
pub enum PackState {
    Installed,
    NotInstalled,
    Downloading { downloaded: u64, total: u64, cancel: Arc<AtomicBool> },
    Failed(String),
}

impl PackState {
    pub fn is_installed(&self) -> bool {
        matches!(self, PackState::Installed)
    }
}

/// Why Settings opened on its own before a conversion.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// `pages` scanned pages in `file` need the text model.
    ScannedPages { file: String, pages: usize },
    /// OCR is set to Always but the text model is missing.
    OcrAlways,
}

pub struct Models {
    pub dir: PathBuf,
    pub engine: SharedEngine,
    pub packs: HashMap<Pack, PackState>,
    /// The user allows the GPU.
    pub use_gpu: bool,
    /// Where the models ran in the last conversion, e.g. "GPU (NVIDIA …)".
    pub last_device: Option<String>,
    pub settings_open: bool,
    pub notice: Option<Notice>,
    /// Start the waiting conversion once the text model is installed.
    pub convert_when_ready: bool,
}

impl Models {
    pub fn new(use_gpu: bool) -> Self {
        let dir = catalog::models_dir();
        let installed = catalog::installed_packs(&dir);
        let packs = Pack::ALL
            .into_iter()
            .map(|p| (p, if installed.contains(&p) { PackState::Installed } else { PackState::NotInstalled }))
            .collect();
        let engine = Arc::new(Mutex::new(OcrEngine::new(&dir)));
        Self {
            dir,
            engine,
            packs,
            use_gpu,
            last_device: None,
            settings_open: false,
            notice: None,
            convert_when_ready: false,
        }
    }

    /// True when OCR can read `language` with the installed models.
    pub fn reads(&self, language: Language) -> bool {
        match language.support() {
            LanguageSupport::BuiltIn => true,
            LanguageSupport::Pack(pack) => self.has(pack),
            LanguageSupport::Unavailable => false,
        }
    }

    pub fn has(&self, pack: Pack) -> bool {
        self.packs.get(&pack).is_some_and(PackState::is_installed)
    }

    pub fn state(&self, pack: Pack) -> PackState {
        self.packs.get(&pack).cloned().unwrap_or(PackState::NotInstalled)
    }

    pub fn acceleration(&self) -> Acceleration {
        if self.use_gpu { Acceleration::Auto } else { Acceleration::CpuOnly }
    }

    /// "GPU" or "CPU" for the progress card.
    pub fn device_short(&self) -> &'static str {
        let label = self.device_label();
        if label.starts_with("GPU") { "GPU" } else { "CPU" }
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
}

enum DownloadEvent {
    Progress { downloaded: u64, total: u64 },
    Done(Result<(), String>),
}

impl Workspace {
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.models.settings_open = true;
        cx.notify();
    }

    /// Closes Settings; a conversion waiting for models is dropped.
    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.models.settings_open = false;
        self.models.notice = None;
        self.models.convert_when_ready = false;
        cx.notify();
    }

    /// Opens Settings with a notice that the PDF needs the text model; the
    /// conversion starts once it is installed.
    pub fn ask_for_text_model(&mut self, notice: Notice, cx: &mut Context<Self>) {
        self.models.notice = Some(notice);
        self.models.convert_when_ready = true;
        self.models.settings_open = true;
        cx.notify();
    }

    /// The notice's "Convert without OCR".
    pub fn convert_without_ocr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings(cx);
        self.start_conversion_now(window, cx);
    }

    pub fn toggle_gpu(&mut self, cx: &mut Context<Self>) {
        self.models.use_gpu = !self.models.use_gpu;
        self.models.last_device = None;
        self.store.use_gpu = Some(self.models.use_gpu);
        self.store.save();
        cx.notify();
    }

    pub fn cancel_pack_download(&mut self, pack: Pack, cx: &mut Context<Self>) {
        if let Some(PackState::Downloading { cancel, .. }) = self.models.packs.get(&pack) {
            cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    pub fn download_pack(&mut self, pack: Pack, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.models.state(pack), PackState::Installed | PackState::Downloading { .. }) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let total = catalog::pack_info(pack).size();
        self.models.packs.insert(pack, PackState::Downloading { downloaded: 0, total, cancel: cancel.clone() });
        self.push_log(LogLevel::Info, format!("Downloading {}", catalog::pack_info(pack).title));

        let dir = self.models.dir.clone();
        let (tx, mut rx) = mpsc::unbounded::<DownloadEvent>();
        std::thread::Builder::new()
            .name("model-download".into())
            .spawn(move || {
                let progress_tx = tx.clone();
                let result = pdftomd_ocr::download::download_pack(&dir, pack, &cancel, |p| {
                    let _ = progress_tx
                        .unbounded_send(DownloadEvent::Progress { downloaded: p.downloaded, total: p.total });
                });
                let _ = tx.unbounded_send(DownloadEvent::Done(result.map_err(|e| format!("{e:#}"))));
            })
            .expect("spawn download thread");

        cx.spawn_in(window, async move |this, cx| {
            let mut last_paint = Instant::now();
            while let Some(event) = rx.next().await {
                let done = matches!(event, DownloadEvent::Done(_));
                let alive = this
                    .update_in(cx, |this, window, cx| match event {
                        DownloadEvent::Progress { downloaded, total } => {
                            if let Some(PackState::Downloading { downloaded: d, total: t, .. }) =
                                this.models.packs.get_mut(&pack)
                            {
                                *d = downloaded;
                                *t = total;
                            }
                            if last_paint.elapsed().as_millis() > 100 {
                                last_paint = Instant::now();
                                cx.notify();
                            }
                        }
                        DownloadEvent::Done(result) => {
                            this.on_pack_downloaded(pack, result, window, cx);
                            cx.notify();
                        }
                    })
                    .is_ok();
                if done || !alive {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn on_pack_downloaded(
        &mut self,
        pack: Pack,
        result: Result<(), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = catalog::pack_info(pack).title;
        match result {
            Ok(()) => {
                // The engine re-checks installed packs when the next conversion starts.
                self.models.packs.insert(pack, PackState::Installed);
                self.push_log(LogLevel::Info, format!("Installed {title}"));
                if pack == Pack::Text && self.models.convert_when_ready {
                    self.close_settings(cx);
                    self.start_conversion_now(window, cx);
                }
            }
            Err(message) if message.contains("cancelled") => {
                self.models.packs.insert(pack, PackState::NotInstalled);
            }
            Err(message) => {
                self.push_log(LogLevel::Error, format!("Could not download {title}: {message}"));
                self.models.packs.insert(pack, PackState::Failed(message));
            }
        }
    }
}

/// What "Basic quality" means, after "Read by Tesseract: ".
pub const BASIC_QUALITY: &str =
    "good on clean printed pages, weaker on poor scans and photos — still far better than no OCR.";

/// Languages matching `query`: best matches first, then the ones that can be
/// read with installed models, then by name. `usable_only` drops the rest.
pub fn search_languages(query: &str, reads: impl Fn(Language) -> bool, usable_only: bool) -> Vec<Language> {
    let mut hits: Vec<(u8, bool, &str, Language)> = Language::ALL
        .iter()
        .copied()
        .filter(|l| !usable_only || reads(*l))
        .filter_map(|l| l.search_rank(query).map(|rank| (rank, !reads(l), l.name(), l)))
        .collect();
    hits.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    hits.into_iter().map(|h| h.3).collect()
}

#[cfg(test)]
mod tests {
    use super::search_languages;
    use pdftomd_ocr::catalog::Pack;
    use pdftomd_ocr::{Language, LanguageSupport};

    fn code(l: &Language) -> &'static str {
        l.code()
    }

    #[test]
    fn installed_languages_come_first() {
        let reads = |l: Language| matches!(l.support(), LanguageSupport::BuiltIn | LanguageSupport::Pack(Pack::Latin));
        let all = search_languages("", reads, false);
        assert_eq!(all.len(), Language::ALL.len());
        let first_unread = all.iter().position(|l| !reads(*l)).unwrap();
        assert!(all[..first_unread].iter().all(|l| reads(*l)));
        assert_eq!(code(&all[0]), "af", "alphabetical among installed");

        let usable = search_languages("", reads, true);
        assert!(usable.iter().all(|l| reads(*l)));
        assert!(usable.iter().any(|l| l.code() == "de"));
        assert!(!usable.iter().any(|l| l.code() == "hi"));
    }

    #[test]
    fn search_narrows_the_list() {
        let none = |_: Language| false;
        let hits: Vec<_> = search_languages("beng", none, false).iter().map(code).collect();
        assert_eq!(hits, ["bn"]);
        assert!(search_languages("devanagari", none, false).iter().any(|l| l.code() == "mr"));
    }
}
