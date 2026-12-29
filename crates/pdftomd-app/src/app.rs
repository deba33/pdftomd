//! The window's state and actions: which screen is shown, the open PDF,
//! conversion, and page rendering. Each screen draws itself in `screens/`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_core::analysis::PageAnalyzer;
use pdftomd_core::{
    ConvertError, ConvertOptions, ConvertOutput, DocumentInfo, Focus, LogLevel, OcrMode, PageRenderer, Progress,
    ReadingOrder,
};
use pdftomd_ocr::{Language, Pack};

use crate::editors::{self, EditorChoice};
use crate::models::{Models, Notice};
use crate::screens::done::MdLine;
use crate::store::{RecentStatus, Store};

actions!(pdftomd, [OpenFile, Convert, GoHome]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", OpenFile, None),
        KeyBinding::new("ctrl-enter", Convert, None),
        KeyBinding::new("alt-home", GoHome, None),
    ]);
}

/// Width, in pixels, at which pages are rasterised for the viewer.
pub const RENDER_WIDTH: u32 = 1100;
/// Rendered pages kept in memory around the visible one.
const PAGE_CACHE: usize = 16;

/// The screens of the design (FigCraft page "v2 — Dark").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// 01: file picker and recents.
    Home,
    /// 02: conversion options for the picked PDF.
    Options,
    /// 03: progress and log.
    Converting,
    /// 04: PDF beside its raw Markdown.
    Done,
}

pub struct OpenDocument {
    pub path: PathBuf,
    pub name: SharedString,
    pub size: u64,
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

    pub fn folder(&self) -> String {
        self.path.parent().map(|p| p.display().to_string()).unwrap_or_default()
    }
}

pub enum Conversion {
    Idle,
    Running {
        done: u32,
        total: u32,
        step: SharedString,
        started: Instant,
        cancel: Arc<AtomicBool>,
        /// Tables and formulas recognised so far.
        found: (usize, usize),
        /// Language detected so far.
        language: Option<SharedString>,
    },
    Done {
        elapsed: Duration,
        output: ConvertOutput,
    },
}

pub struct LogEntry {
    pub time: SharedString,
    pub level: LogLevel,
    pub message: SharedString,
}

pub struct Workspace {
    pub focus: FocusHandle,
    pub screen: Screen,
    pub store: Store,
    pub options: ConvertOptions,
    /// `None` means detect the language of each page.
    pub language: Option<Language>,
    pub editor: EditorChoice,
    pub page_range: Entity<InputState>,
    pub password: Entity<InputState>,
    /// Search boxes for languages in Settings and in the Options picker.
    pub language_search: Entity<InputState>,
    pub language_filter: Entity<InputState>,
    pub document: Option<OpenDocument>,
    pub conversion: Conversion,
    /// Shown on the Options screen after a failed or cancelled conversion.
    pub error: Option<SharedString>,
    pub log: Vec<LogEntry>,
    pub log_visible: bool,
    /// The converted Markdown, one entry per line, for the Done screen.
    pub md_lines: Vec<MdLine>,
    pub markdown_path: Option<PathBuf>,
    pub pdf_scroll: UniformListScrollHandle,
    pub md_scroll: UniformListScrollHandle,
    pub current_page: u32,
    pub zoom: f32,
    pub models: Models,
    /// The region being read during a conversion.
    pub focus_region: Option<Focus>,
    /// Open menus on the Options and Settings screens.
    pub menu: Option<Menu>,
    /// Replace the existing Markdown when the pending conversion starts.
    pending_overwrite: bool,
    /// The basic-quality note was logged for this conversion.
    basic_noted: bool,
    _subscriptions: Vec<Subscription>,
}

/// A dropdown that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Language,
    Editor,
}

impl Workspace {
    pub fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page_range = cx.new(|cx| InputState::new(window, cx).placeholder("All  (e.g. 1-5, 8)"));
        let password = cx.new(|cx| InputState::new(window, cx).placeholder("Not needed").masked(true));
        let language_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search languages…"));
        let language_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Search languages…"));

        let repaint = |_: &mut Self, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        };
        let subscriptions = vec![
            cx.subscribe(&language_search, repaint),
            cx.subscribe(&language_filter, repaint),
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
        ];

        Self {
            focus: cx.focus_handle(),
            screen: Screen::Home,
            options: ConvertOptions::default(),
            language: None,
            editor: editors::resolve(store.editor.as_deref()),
            page_range,
            password,
            language_search,
            language_filter,
            document: None,
            conversion: Conversion::Idle,
            error: None,
            log: Vec::new(),
            log_visible: store.log_visible.unwrap_or(true),
            md_lines: Vec::new(),
            markdown_path: None,
            pdf_scroll: UniformListScrollHandle::new(),
            md_scroll: UniformListScrollHandle::new(),
            current_page: 0,
            zoom: 1.0,
            models: Models::new(store.use_gpu.unwrap_or(true)),
            focus_region: None,
            menu: None,
            pending_overwrite: false,
            basic_noted: false,
            store,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_converting(&self) -> bool {
        matches!(self.conversion, Conversion::Running { .. })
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

    pub fn toggle_log(&mut self, cx: &mut Context<Self>) {
        self.log_visible = !self.log_visible;
        self.store.log_visible = Some(self.log_visible);
        self.store.save();
        cx.notify();
    }

    pub fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = if self.menu == Some(menu) { None } else { Some(menu) };
        cx.notify();
    }

    pub fn set_language(&mut self, language: Option<Language>, cx: &mut Context<Self>) {
        self.language = language;
        self.menu = None;
        cx.notify();
    }

    pub fn set_editor(&mut self, editor: EditorChoice, cx: &mut Context<Self>) {
        self.store.editor = Some(editor.key());
        self.store.save();
        self.editor = editor;
        self.menu = None;
        cx.notify();
    }

    /// Lets the user pick any program as the editor.
    pub fn choose_custom_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose editor".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            this.update(cx, |this, cx| this.set_editor(EditorChoice::Custom(path), cx)).ok();
        })
        .detach();
    }

    // ----- Navigation --------------------------------------------------------

    /// Back to the start screen; closes the PDF.
    pub fn go_home(&mut self, _: &GoHome, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_converting() {
            return;
        }
        self.drop_page_images(cx);
        self.document = None;
        self.conversion = Conversion::Idle;
        self.error = None;
        self.md_lines.clear();
        self.markdown_path = None;
        self.menu = None;
        self.screen = Screen::Home;
        cx.notify();
    }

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

    /// Opens a PDF and shows the Options screen.
    pub fn load_document(&mut self, path: PathBuf, _window: &mut Window, cx: &mut Context<Self>) {
        if self.is_converting() {
            return;
        }
        self.error = None;
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            self.error = Some(format!("{} is not a PDF file", display_name(&path)).into());
            cx.notify();
            return;
        }
        match PageRenderer::open(path.clone(), self.options.password.clone()) {
            Ok((renderer, info)) => {
                self.drop_page_images(cx);
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.log.clear();
                self.push_log(LogLevel::Info, format!("Opened {} ({} pages)", display_name(&path), info.page_count));
                self.document = Some(OpenDocument {
                    name: display_name(&path).into(),
                    size,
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
                self.request_pages(0..1, cx);
                self.store.touch(&path, RecentStatus::Opened);
                self.store.save();
                self.screen = Screen::Options;
            }
            Err(ConvertError::PasswordRequired) => {
                self.error = Some(
                    format!("{} is password protected. Enter the password, then open it again.", display_name(&path))
                        .into(),
                );
            }
            Err(err) => self.error = Some(format!("Could not open {}: {err}", display_name(&path)).into()),
        }
        cx.notify();
    }

    /// Shows a finished conversion (a recent file) on the Done screen.
    pub fn open_converted(&mut self, pdf: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.load_document(pdf.clone(), window, cx);
        let md = pdf.with_extension("md");
        if self.document.is_some()
            && let Ok(text) = std::fs::read_to_string(&md)
        {
            self.md_lines = crate::screens::done::classify(&text);
            self.markdown_path = Some(md);
            self.conversion = Conversion::Idle;
            self.screen = Screen::Done;
            cx.notify();
        }
    }

    // ----- Page rendering ----------------------------------------------------

    /// Requests renders for `range` (0-based page indices) that aren't cached.
    pub fn request_pages(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let Some(doc) = self.document.as_mut() else { return };
        for index in range {
            let index = index as u32;
            if index >= doc.info.page_count
                || doc.pages.contains_key(&index)
                || doc.pending.contains(&index)
                || doc.failed.contains(&index)
            {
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

    /// The rendered page, requesting it if needed.
    pub fn page_image(&mut self, index: u32, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let image = self.document.as_ref()?.pages.get(&index).cloned();
        if image.is_none() {
            self.request_pages(index as usize..index as usize + 1, cx);
        }
        image
    }

    fn evict_far_pages(&mut self, cx: &mut Context<Self>) {
        let current = self.focus_region.as_ref().map(|f| f.page.saturating_sub(1)).unwrap_or(self.current_page);
        let Some(doc) = self.document.as_mut() else { return };
        if doc.pages.len() <= PAGE_CACHE {
            return;
        }
        let mut indices: Vec<u32> = doc.pages.keys().copied().filter(|i| *i != 0).collect();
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
        if self.is_converting() || self.screen != Screen::Options {
            return;
        }
        let Some(doc) = self.document.as_ref() else { return };
        let md = doc.path.with_extension("md");
        if md.exists() {
            let answer = window.prompt(
                PromptLevel::Warning,
                &format!("{} already exists", display_name(&md)),
                Some("Converting again replaces it."),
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

    /// Asks for the text model first when the PDF needs OCR and it is missing.
    fn prepare_conversion(&mut self, overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_overwrite = overwrite;
        let needs_text = self.options.ocr_mode != OcrMode::Off && !self.models.has(Pack::Text);
        if !needs_text {
            self.start_conversion_now(window, cx);
            return;
        }
        if self.options.ocr_mode == OcrMode::Always {
            self.ask_for_text_model(Notice::OcrAlways, cx);
            return;
        }
        let Some(doc) = self.document.as_ref() else { return };
        let (path, password, range) =
            (doc.path.clone(), self.options.password.clone(), self.options.page_range.clone());
        let file = doc.name.to_string();
        let task = cx
            .background_executor()
            .spawn(async move { pdftomd_core::scan_for_image_pages(&path, password.as_deref(), &range) });
        cx.spawn_in(window, async move |this, cx| {
            let scanned = task.await;
            this.update_in(cx, |this, window, cx| match scanned {
                Ok(pages) if !pages.is_empty() => {
                    this.ask_for_text_model(Notice::ScannedPages { file, pages: pages.len() }, cx)
                }
                _ => this.start_conversion_now(window, cx),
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
        options.language = self.language.map(|l| l.code().to_string());
        let cancel = Arc::new(AtomicBool::new(false));
        let engine = self.models.engine.clone();
        let acceleration = self.models.acceleration();
        self.focus_region = None;
        self.error = None;
        self.menu = None;
        self.conversion = Conversion::Running {
            done: 0,
            total: 0,
            step: "Starting".into(),
            started: Instant::now(),
            cancel: cancel.clone(),
            found: (0, 0),
            language: self.language.map(|l| SharedString::from(l.name())),
        };
        self.screen = Screen::Converting;
        self.basic_noted = false;
        if let Some(lang) = self.language {
            self.note_basic_quality(lang);
        }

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
                    .update_in(cx, |this, _window, cx| {
                        match event {
                            Event::Progress(p) => this.on_progress(p, cx),
                            Event::Finished(result, cancelled, device) => {
                                if device.is_some() {
                                    this.models.last_device = device;
                                }
                                this.on_finished(result, cancelled, cx);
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

    /// Logs once per conversion that `lang` is read by Tesseract, or that its
    /// model is missing.
    fn note_basic_quality(&mut self, lang: Language) {
        if self.basic_noted || !lang.is_basic() {
            return;
        }
        self.basic_noted = true;
        if self.models.reads(lang) {
            let note = format!("{} is read by Tesseract: {}", lang.name(), crate::models::BASIC_QUALITY);
            self.push_log(LogLevel::Warning, note);
        } else {
            self.push_log(
                LogLevel::Warning,
                format!("Get the {} model in Settings to read scanned pages", lang.name()),
            );
        }
    }

    fn on_progress(&mut self, progress: Progress, cx: &mut Context<Self>) {
        if let Conversion::Running { found, language, .. } = &mut self.conversion {
            if let Some(f) = progress.found {
                *found = f;
            }
            if let Some(l) = &progress.language {
                *language = Some(l.clone().into());
            }
        }
        if let Some(lang) = progress.language.as_deref().and_then(Language::from_name) {
            self.note_basic_quality(lang);
        }
        if let Some(focus) = progress.focus.clone() {
            let page = focus.page.saturating_sub(1);
            if let Conversion::Running { step, .. } = &mut self.conversion {
                *step = format!("{} on page {}", focus.label, focus.page).into();
            }
            self.focus_region = Some(focus);
            self.request_pages(page as usize..page as usize + 2, cx);
            return; // region updates go to the preview and the step text, not the log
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

    fn on_finished(&mut self, result: Result<ConvertOutput, String>, cancelled: bool, _cx: &mut Context<Self>) {
        let started = match &self.conversion {
            Conversion::Running { started, .. } => *started,
            _ => Instant::now(),
        };
        self.focus_region = None;
        match result {
            Ok(output) => {
                self.md_lines = crate::screens::done::classify(&output.markdown);
                self.markdown_path = Some(output.markdown_path.clone());
                self.md_scroll = UniformListScrollHandle::new();
                self.pdf_scroll = UniformListScrollHandle::new();
                if let Some(doc) = &self.document {
                    let status = if output.ocr_pages.is_empty() {
                        RecentStatus::Converted
                    } else {
                        RecentStatus::ConvertedWithOcr
                    };
                    self.store.touch(&doc.path.clone(), status);
                    self.store.save();
                }
                self.conversion = Conversion::Done { elapsed: started.elapsed(), output };
                self.screen = Screen::Done;
            }
            Err(_) if cancelled => {
                self.push_log(LogLevel::Warning, "Conversion cancelled");
                self.error = Some("Conversion cancelled.".into());
                self.conversion = Conversion::Idle;
                self.screen = Screen::Options;
            }
            Err(message) => {
                self.push_log(LogLevel::Error, message.clone());
                self.error = Some(format!("Conversion failed: {message}").into());
                self.conversion = Conversion::Idle;
                self.screen = Screen::Options;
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

    // ----- Done screen -------------------------------------------------------

    pub fn copy_markdown(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.markdown_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub fn reveal_markdown(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = &self.markdown_path {
            cx.reveal_path(path);
        }
    }

    /// Opens the Markdown in the editor chosen in Settings.
    pub fn open_in_editor(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.markdown_path.clone() else { return };
        match self.editor.executable() {
            None => cx.open_with_system(&path),
            Some(program) => {
                if let Err(err) = editors::launch(&program, &path) {
                    self.push_log(LogLevel::Error, format!("Could not start {}: {err}", self.editor.label()));
                    cx.open_with_system(&path);
                }
            }
        }
    }

    // ----- Options -----------------------------------------------------------

    pub fn set_ocr_mode(&mut self, index: usize, cx: &mut Context<Self>) {
        self.options.ocr_mode = [OcrMode::Auto, OcrMode::Always, OcrMode::Off][index];
        cx.notify();
    }

    pub fn set_reading_order(&mut self, index: usize, cx: &mut Context<Self>) {
        self.options.reading_order = [ReadingOrder::Auto, ReadingOrder::PdfOrder][index];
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
