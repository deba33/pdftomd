//! Public option, progress and result types shared by the engine and the UI.

use std::path::PathBuf;
use std::sync::Arc;

use crate::geometry::Rect;

/// File format used for images extracted from the PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
        }
    }
}

/// How page content is put into reading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadingOrder {
    /// Detect columns and blocks from the page geometry (recursive XY-cut).
    #[default]
    Auto,
    /// Keep the order in which text appears in the PDF content stream.
    PdfOrder,
}

/// Whether image-only pages are sent to OCR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OcrMode {
    /// OCR only pages that have no usable text layer.
    #[default]
    Auto,
    /// OCR every page, ignoring the text layer.
    Always,
    /// Never OCR; image-only pages are exported as images.
    Off,
}

/// Everything the user can configure for one conversion.
#[derive(Debug, Clone)]
pub struct ConvertOptions {
    /// Pages to convert, e.g. `"1-3, 7"`. Empty means all pages.
    pub page_range: String,
    pub password: Option<String>,
    pub image_format: ImageFormat,
    pub reading_order: ReadingOrder,
    pub ocr_mode: OcrMode,
    /// Replace an existing Markdown file beside the PDF.
    pub overwrite: bool,
    /// Look for tables, formulas and figures with the layout model, when installed.
    pub detect_layout: bool,
    /// Language code (e.g. "hi") to read every page in; `None` detects it per page.
    pub language: Option<String>,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            page_range: String::new(),
            password: None,
            image_format: ImageFormat::default(),
            reading_order: ReadingOrder::default(),
            ocr_mode: OcrMode::default(),
            overwrite: false,
            detect_layout: true,
            language: None,
        }
    }
}

/// The part of a page being analysed, for highlighting in the viewer.
#[derive(Debug, Clone)]
pub struct Focus {
    /// 1-based page number.
    pub page: u32,
    /// The region as fractions (0..1) of the page width and height.
    pub bbox: Rect,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

/// A progress report emitted while converting.
#[derive(Debug, Clone)]
pub struct Progress {
    pub level: LogLevel,
    pub message: String,
    /// `(pages done, pages total)` when the report is about page progress.
    pub pages: Option<(u32, u32)>,
    /// The region being read, if any.
    pub focus: Option<Focus>,
    /// Markdown of the pages converted so far.
    pub preview: Option<Arc<str>>,
    /// `(tables, formulas)` recognised so far.
    pub found: Option<(usize, usize)>,
    /// The document's language, once known (e.g. "English").
    pub language: Option<String>,
}

impl Progress {
    pub fn info(message: impl Into<String>) -> Self {
        Self {
            level: LogLevel::Info,
            message: message.into(),
            pages: None,
            focus: None,
            preview: None,
            found: None,
            language: None,
        }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            level: LogLevel::Warning,
            message: message.into(),
            pages: None,
            focus: None,
            preview: None,
            found: None,
            language: None,
        }
    }
}

/// The result of a successful conversion.
#[derive(Debug, Clone)]
pub struct ConvertOutput {
    pub markdown_path: PathBuf,
    pub markdown: String,
    pub image_count: usize,
    /// 1-based numbers of pages that had no text layer and still need OCR.
    pub pages_without_text: Vec<u32>,
    /// 1-based numbers of pages read with OCR.
    pub ocr_pages: Vec<u32>,
    pub tables: usize,
    pub formulas: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("{0} already exists")]
    OutputExists(PathBuf),
    #[error("the PDF is password protected; enter the correct password")]
    PasswordRequired,
    #[error("conversion cancelled")]
    Cancelled,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}
