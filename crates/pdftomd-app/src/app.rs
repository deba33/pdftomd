//! The main window: state, actions and the conversion/rendering plumbing.
//! Rendering of each region lives in `views/`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::component::input::{EditorState, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_core::analysis::PageAnalyzer;
use pdftomd_core::{
    ConvertError, ConvertOptions, ConvertOutput, DocumentInfo, Focus, ImageFormat, LogLevel, OcrMode, PageRenderer,
    Progress, ReadingOrder,
};
use pdftomd_ocr::Pack;

use crate::models::{DialogReason, Models};
use crate::store::{RecentStatus, Store};
use crate::theme::{self, Appearance};

actions!(pdftomd, [OpenFile, SaveMarkdown, Convert, ToggleTheme, CloseFile]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", OpenFile, None),
        KeyBinding::new("ctrl-s", SaveMarkdown, None),
        KeyBinding::new("ctrl-enter", Convert, None),
        KeyBinding::new("ctrl-shift-l", ToggleTheme, None),
        KeyBinding::new("ctrl-w", CloseFile, None),
    ]);
}

/// Width, in pixels, at which pages are rasterised for the viewer.
pub const RENDER_WIDTH: u32 = 1100;
/// Rendered pages kept in memory around the visible one.
const PAGE_CACHE: usize = 16;

pub struct OpenDocument {
    pub path: PathBuf,
    pub name: SharedString,
    pub size_label: SharedString,
    pub info: DocumentInfo,
    pub renderer: Arc<PageRenderer>,
    pub pages: HashMap<u32, Arc<RenderImage>>,
    pub pending: HashSet<u32>,
    pub failed: HashSet<u32>,
}

impl OpenDocument {
    /// Height / width of the first page, used for every row of the viewer.
    pub fn aspect(&self) -> f32 {
        self.info.page_sizes.first().map(|(w, h)| if *w > 0.0 { h / w } else { 1.414 }).unwrap_or(1.414)
    }
}

pub enum Conversion {
    Idle,
    Running { done: u32, total: u32, step: SharedString, started: Instant, cancel: Arc<AtomicBool> },
    Done { elapsed: Duration, output: ConvertOutput },
    Failed(SharedString),
}

pub struct LogEntry {
    pub time: SharedString,
    pub level: LogLevel,
    pub message: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MarkdownMode {
    Source,
    Preview,
}

pub struct Workspace {
    pub focus: FocusHandle,
    pub appearance: Appearance,
    pub store: Store,
    pub options: ConvertOptions,
    pub page_range: Entity<InputState>,
    pub password: Entity<InputState>,
    pub document: Option<OpenDocument>,
    pub conversion: Conversion,
    pub log: Vec<LogEntry>,
    pub log_visible: bool,
    pub editor: Entity<EditorState>,
    pub markdown_mode: MarkdownMode,
    /// Where the editor's text is saved; set once a conversion finishes.
    pub markdown_path: Option<PathBuf>,
    pub markdown_dirty: bool,
    pub preview_text: SharedString,
    pub pdf_scroll: UniformListScrollHandle,
    pub current_page: u32,
    pub zoom: f32,
    pub models: Models,
    /// The region being read during a conversion, shown on the PDF.
    pub focus_region: Option<Focus>,
    /// Markdown of the pages converted so far, shown while converting.
    pub live_preview: SharedString,
    /// True while looking for scanned pages before a conversion.
    pub checking_scan: bool,
    /// Replace the existing Markdown when the pending conversion starts.
    pending_overwrite: bool,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(appearance: Appearance, store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store_use_gpu = store.use_gpu.unwrap_or(true);
        let page_range = cx.new(|cx| InputState::new(window, cx).placeholder("All pages  (e.g. 1-5, 8)"));
        let password = cx.new(|cx| InputState::new(window, cx).placeholder("Not needed").masked(true));
        let editor = cx.new(|cx| EditorState::new(window, cx).language("markdown").line_number(true).soft_wrap(true));

        let subscriptions = vec![
            cx.subscribe(&page_range, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.options.page_range = input.read(cx).value().to_string();
                }
            }),
            cx.subscribe(&password, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    this.options.password = (!value.is_empty()).then_some(value);
                }
            }),
            cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) && this.markdown_path.is_some() {
                    this.markdown_dirty = true;
                    cx.notify();
                }
            }),
        ];

        Self {
            focus: cx.focus_handle(),
            appearance,
            store,
            options: ConvertOptions::default(),
            page_range,
            password,
            document: None,
            conversion: Conversion::Idle,
            log: Vec::new(),
            log_visible: true,
            editor,
            markdown_mode: MarkdownMode::Source,
            markdown_path: None,
            markdown_dirty: false,
            preview_text: SharedString::default(),
            pdf_scroll: UniformListScrollHandle::new(),
            current_page: 0,
            zoom: 1.0,
            models: Models::new(store_use_gpu),
            focus_region: None,
            live_preview: SharedString::default(),
            checking_scan: false,
            pending_overwrite: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_converting(&self) -> bool {
        matches!(self.conversion, Conversion::Running { .. }) || self.checking_scan
    }

    pub fn push_log(&mut self, level: LogLevel, message: impl Into<SharedString>) {
        self.log.push(LogEntry { time: clock_time().into(), level, message: message.into() });
        if self.log.len() > 500 {
            self.log.drain(..100);
        }
    }

    pub fn warning_count(&self) -> usize {
        self.log.iter().filter(|e| e.level == LogLevel::Warning).count()
    }

    // ----- Theme -------------------------------------------------------------

    pub fn toggle_theme(&mut self, _: &ToggleTheme, window: &mut Window, cx: &mut Context<Self>) {
        self.appearance = self.appearance.toggled();
        theme::apply(self.appearance, Some(window), cx);
        self.store.theme = Some(if self.appearance.is_dark() { "dark" } else { "light" }.into());
        self.store.save();
        cx.notify();
    }

    // ----- Opening files -----------------------------------------------------

    pub fn open_file(&mut self, _: &OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_converting() {
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open PDF".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            this.update_in(cx, |this, window, cx| this.load_document(path, window, cx)).ok();
        })
        .detach();
    }

    pub fn close_file(&mut self, _: &CloseFile, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_converting() {
            return;
        }
        self.drop_page_images(cx);
        self.document = None;
        self.conversion = Conversion::Idle;
        self.markdown_path = None;
        self.markdown_dirty = false;
        self.preview_text = SharedString::default();
        self.editor.update(cx, |e, cx| e.set_value("", window, cx));
        cx.notify();
    }

    pub fn load_document(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_converting() {
            return;
        }
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            self.push_log(LogLevel::Error, format!("{} is not a PDF file", display_name(&path)));
            cx.notify();
            return;
        }
        let password = self.options.password.clone();
        let opened = PageRenderer::open(path.clone(), password);
        match opened {
            Ok((renderer, info)) => {
                self.drop_page_images(cx);
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.push_log(LogLevel::Info, format!("Opened {} ({} pages)", display_name(&path), info.page_count));
                self.document = Some(OpenDocument {
                    name: display_name(&path).into(),
                    size_label: format!(
                        "{} page{} · {}",
                        info.page_count,
                        if info.page_count == 1 { "" } else { "s" },
                        pdftomd_core::validation::format_file_size(size)
                    )
                    .into(),
                    path: path.clone(),
                    info,
                    renderer: Arc::new(renderer),
                    pages: HashMap::new(),
                    pending: HashSet::new(),
                    failed: HashSet::new(),
                });
                self.conversion = Conversion::Idle;
                self.current_page = 0;
                self.pdf_scroll = UniformListScrollHandle::new();
                self.load_existing_markdown(&path, window, cx);
                self.store.touch(&path, RecentStatus::Opened);
                self.store.save();
            }
            Err(ConvertError::PasswordRequired) => {
                self.push_log(
                    LogLevel::Warning,
                    format!("{} is password protected. Enter the password, then open it again.", display_name(&path)),
                );
            }
            Err(err) => {
                self.push_log(LogLevel::Error, format!("Could not open {}: {err}", display_name(&path)));
            }
        }
        cx.notify();
    }

    /// Shows an earlier conversion if `<name>.md` already sits beside the PDF.
    fn load_existing_markdown(&mut self, pdf: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let md = pdf.with_extension("md");
        let text = std::fs::read_to_string(&md).ok();
        self.markdown_path = text.as_ref().map(|_| md.clone());
        self.markdown_dirty = false;
        let text = text.unwrap_or_default();
        self.preview_text = text.clone().into();
        self.editor.update(cx, |e, cx| e.set_value(text, window, cx));
        if self.markdown_path.is_some() {
            self.push_log(LogLevel::Info, format!("Loaded the existing {}", display_name(&md)));
        }
    }

    // ----- Page rendering ----------------------------------------------------

    /// Requests renders for `range` (0-based page indices) that aren't cached.
    pub fn request_pages(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let Some(doc) = self.document.as_mut() else { return };
        for index in range {
            let index = index as u32;
            if doc.pages.contains_key(&index) || doc.pending.contains(&index) || doc.failed.contains(&index) {
                continue;
            }
            doc.pending.insert(index);
            let rx = doc.renderer.render(index, RENDER_WIDTH);
            let path = doc.path.clone();
            let task = cx.background_executor().spawn(async move { rx.recv() });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                this.update(cx, |this, cx| {
                    let Some(doc) = this.document.as_mut().filter(|d| d.path == path) else { return };
                    doc.pending.remove(&index);
                    match result {
                        Ok(Ok(page)) => {
                            doc.pages.insert(index, Arc::new(to_render_image(page)));
                        }
                        _ => {
                            doc.failed.insert(index);
                        }
                    }
                    this.evict_far_pages(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    fn evict_far_pages(&mut self, cx: &mut Context<Self>) {
        let current = self.current_page;
        let Some(doc) = self.document.as_mut() else { return };
        if doc.pages.len() <= PAGE_CACHE {
            return;
        }
        let mut indices: Vec<u32> = doc.pages.keys().copied().collect();
        indices.sort_by_key(|i| std::cmp::Reverse(i.abs_diff(current)));
        let excess = doc.pages.len() - PAGE_CACHE;
        for index in indices.into_iter().take(excess) {
            if let Some(image) = doc.pages.remove(&index) {
                cx.drop_image(image, None);
            }
        }
    }

    fn drop_page_images(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.document.as_mut() {
            for (_, image) in doc.pages.drain() {
                cx.drop_image(image, None);
            }
        }
    }

    pub fn zoom_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.zoom = (self.zoom + delta).clamp(0.5, 2.0);
        cx.notify();
    }

    // ----- Conversion --------------------------------------------------------

    pub fn convert(&mut self, _: &Convert, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_converting() {
            return;
        }
        let Some(doc) = self.document.as_ref() else { return };
        let pdf = doc.path.clone();
        let md = pdf.with_extension("md");
        if md.exists() {
            let answer = window.prompt(
                PromptLevel::Warning,
                &format!("{} already exists", display_name(&md)),
                Some("Converting again replaces it, including any edits you saved."),
                &["Replace", "Cancel"],
                cx,
            );
            cx.spawn_in(window, async move |this, cx| {
                if answer.await == Ok(0) {
                    this.update_in(cx, |this, window, cx| this.prepare_conversion(true, window, cx)).ok();
                }
            })
            .detach();
        } else {
            self.prepare_conversion(false, window, cx);
        }
    }

    /// Offers the OCR models first when the PDF needs them and they are missing.
    fn prepare_conversion(&mut self, overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_overwrite = overwrite;
        let needs_text = self.options.ocr_mode != OcrMode::Off && !self.models.has(Pack::Text);
        if !needs_text {
            self.start_conversion_now(window, cx);
            return;
        }
        if self.options.ocr_mode == OcrMode::Always {
            self.open_models_dialog(DialogReason::OcrAlways, true, cx);
            return;
        }
        let Some(doc) = self.document.as_ref() else { return };
        let (path, password, range) =
            (doc.path.clone(), self.options.password.clone(), self.options.page_range.clone());
        let file = doc.name.to_string();
        self.checking_scan = true;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { pdftomd_core::scan_for_image_pages(&path, password.as_deref(), &range) });
        cx.spawn_in(window, async move |this, cx| {
            let scanned = task.await;
            this.update_in(cx, |this, window, cx| {
                this.checking_scan = false;
                match scanned {
                    Ok(pages) if !pages.is_empty() => {
                        this.open_models_dialog(DialogReason::ScannedPages { file, pages: pages.len() }, true, cx)
                    }
                    _ => this.start_conversion_now(window, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Starts converting the open PDF with the current options.
    pub fn start_conversion_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.document.as_ref() else { return };
        let pdf = doc.path.clone();
        let overwrite = self.pending_overwrite;
        self.start_conversion(pdf, overwrite, window, cx);
    }

    fn start_conversion(&mut self, pdf: PathBuf, overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = self.options.clone();
        options.overwrite = overwrite;
        let cancel = Arc::new(AtomicBool::new(false));
        let engine = self.models.engine.clone();
        let acceleration = self.models.acceleration();
        self.focus_region = None;
        self.live_preview = SharedString::default();
        self.conversion = Conversion::Running {
            done: 0,
            total: 0,
            step: "Starting".into(),
            started: Instant::now(),
            cancel: cancel.clone(),
        };
        self.log_visible = true;

        enum Event {
            Progress(Progress),
            Finished(Result<ConvertOutput, String>, bool, Option<String>),
        }
        let (tx, mut rx) = mpsc::unbounded::<Event>();
        std::thread::Builder::new()
            .name("convert".into())
            .spawn(move || {
                let progress_tx = tx.clone();
                let mut guard = engine.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                guard.refresh();
                guard.set_acceleration(acceleration);
                let analyzer: Option<&mut dyn PageAnalyzer> =
                    if guard.can_read_text() || guard.can_detect_layout() { Some(&mut *guard) } else { None };
                let result = pdftomd_core::convert_file(&pdf, &options, analyzer, cancel, |p| {
                    let _ = progress_tx.unbounded_send(Event::Progress(p));
                });
                let cancelled = matches!(result, Err(ConvertError::Cancelled));
                let device = guard.device().map(|_| guard.device_label());
                drop(guard);
                let _ = tx.unbounded_send(Event::Finished(result.map_err(|e| e.to_string()), cancelled, device));
            })
            .expect("spawn conversion thread");

        cx.spawn_in(window, async move |this, cx| {
            while let Some(event) = rx.next().await {
                let keep_going = this
                    .update_in(cx, |this, window, cx| {
                        match event {
                            Event::Progress(p) => this.on_progress(p),
                            Event::Finished(result, cancelled, device) => {
                                if device.is_some() {
                                    this.models.last_device = device;
                                }
                                this.on_finished(result, cancelled, window, cx);
                                cx.notify();
                                return false;
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn on_progress(&mut self, progress: Progress) {
        if let Some(preview) = progress.preview.clone() {
            self.live_preview = SharedString::from(preview.to_string());
        }
        if let Some(focus) = progress.focus.clone() {
            if self.focus_region.as_ref().is_none_or(|f| f.page != focus.page) {
                self.pdf_scroll.scroll_to_item(focus.page.saturating_sub(1) as usize, ScrollStrategy::Top);
            }
            if let Conversion::Running { step, .. } = &mut self.conversion {
                *step = format!("{} on page {}", focus.label, focus.page).into();
            }
            self.focus_region = Some(focus);
            return; // region updates go to the viewer and the step text, not the log
        }
        if let Conversion::Running { done, total, step, .. } = &mut self.conversion {
            if let Some((d, t)) = progress.pages {
                *done = d;
                *total = t;
                *step = progress.message.clone().into();
                return; // per-page reports go to the progress bar, not the log
            }
            *step = progress.message.clone().into();
        }
        self.push_log(progress.level, progress.message);
    }

    fn on_finished(
        &mut self,
        result: Result<ConvertOutput, String>,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let started = match &self.conversion {
            Conversion::Running { started, .. } => *started,
            _ => Instant::now(),
        };
        self.focus_region = None;
        self.live_preview = SharedString::default();
        match result {
            Ok(output) => {
                let text = output.markdown.clone();
                self.preview_text = text.clone().into();
                self.editor.update(cx, |e, cx| e.set_value(text, window, cx));
                self.markdown_path = Some(output.markdown_path.clone());
                self.markdown_dirty = false;
                if let Some(doc) = &self.document {
                    let status = if output.ocr_pages.is_empty() {
                        RecentStatus::Converted
                    } else {
                        RecentStatus::ConvertedWithOcr
                    };
                    self.store.touch(&doc.path.clone(), status);
                    self.store.save();
                }
                if !output.ocr_pages.is_empty() || output.tables + output.formulas > 0 {
                    self.push_log(
                        LogLevel::Info,
                        format!(
                            "{} page(s) read with OCR, {} table(s), {} formula(s)",
                            output.ocr_pages.len(),
                            output.tables,
                            output.formulas
                        ),
                    );
                }
                self.conversion = Conversion::Done { elapsed: started.elapsed(), output };
            }
            Err(_) if cancelled => {
                self.push_log(LogLevel::Warning, "Conversion cancelled");
                self.conversion = Conversion::Idle;
            }
            Err(message) => {
                self.push_log(LogLevel::Error, message.clone());
                self.conversion = Conversion::Failed(message.into());
            }
        }
    }

    pub fn cancel_conversion(&mut self, cx: &mut Context<Self>) {
        if let Conversion::Running { cancel, step, .. } = &mut self.conversion {
            cancel.store(true, Ordering::Relaxed);
            *step = "Cancelling…".into();
            cx.notify();
        }
    }

    // ----- Markdown ------------------------------------------------------------

    pub fn save_markdown(&mut self, _: &SaveMarkdown, _: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.markdown_path.clone() else { return };
        let text = self.editor.read(cx).value().to_string();
        match std::fs::write(&path, &text) {
            Ok(()) => {
                self.markdown_dirty = false;
                self.preview_text = text.into();
                self.push_log(LogLevel::Info, format!("Saved {}", display_name(&path)));
            }
            Err(err) => self.push_log(LogLevel::Error, format!("Could not save {}: {err}", display_name(&path))),
        }
        cx.notify();
    }

    pub fn set_markdown_mode(&mut self, mode: MarkdownMode, cx: &mut Context<Self>) {
        if mode == MarkdownMode::Preview {
            self.preview_text = self.editor.read(cx).value();
        }
        self.markdown_mode = mode;
        cx.notify();
    }

    pub fn copy_markdown(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.push_log(LogLevel::Info, "Copied the Markdown to the clipboard");
        cx.notify();
    }

    pub fn reveal_markdown(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = &self.markdown_path {
            cx.reveal_path(path);
        }
    }

    // ----- Options ---------------------------------------------------------------

    pub fn set_ocr_mode(&mut self, index: usize, cx: &mut Context<Self>) {
        self.options.ocr_mode = [OcrMode::Auto, OcrMode::Always, OcrMode::Off][index];
        cx.notify();
    }

    pub fn set_reading_order(&mut self, index: usize, cx: &mut Context<Self>) {
        self.options.reading_order = [ReadingOrder::Auto, ReadingOrder::PdfOrder][index];
        cx.notify();
    }

    pub fn set_detect_layout(&mut self, index: usize, cx: &mut Context<Self>) {
        self.options.detect_layout = index == 0;
        cx.notify();
    }

    pub fn set_image_format(&mut self, index: usize, cx: &mut Context<Self>) {
        self.options.image_format = [ImageFormat::Png, ImageFormat::Jpeg][index];
        cx.notify();
    }
}

pub fn display_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// `HH:MM:SS` in local time.
fn clock_time() -> String {
    let secs = local_seconds_of_day();
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

#[cfg(windows)]
fn local_seconds_of_day() -> u64 {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut t =
        SystemTime { year: 0, month: 0, day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, milliseconds: 0 };
    // SAFETY: GetLocalTime only writes the struct it is given.
    unsafe { GetLocalTime(&mut t) };
    t.hour as u64 * 3600 + t.minute as u64 * 60 + t.second as u64
}

#[cfg(not(windows))]
fn local_seconds_of_day() -> u64 {
    crate::store::now() % 86_400
}

/// Converts PDFium's RGBA output to the BGRA image GPUI draws.
fn to_render_image(page: pdftomd_core::RenderedPage) -> RenderImage {
    let mut bytes = page.rgba;
    for px in bytes.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buffer =
        image::RgbaImage::from_raw(page.width, page.height, bytes).unwrap_or_else(|| image::RgbaImage::new(1, 1));
    RenderImage::new(vec![image::Frame::new(buffer)])
}
