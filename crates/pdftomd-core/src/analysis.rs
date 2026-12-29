//! The interface between the conversion pipeline and an image analyser
//! (OCR, layout detection, table and formula recognition).
//!
//! The core crate only defines what it needs; `pdftomd-ocr` implements it
//! with ONNX models. All coordinates here are pixels of the image passed in.

use image::RgbImage;

use crate::geometry::Rect;

/// A line of text read from an image.
#[derive(Debug, Clone)]
pub struct TextLine {
    pub bbox: Rect,
    pub text: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionKind {
    DocTitle,
    Title,
    Text,
    Table,
    Formula,
    Figure,
    Caption,
    Header,
    Footer,
    PageNumber,
    Footnote,
    Other,
}

/// A layout region found on a page image.
#[derive(Debug, Clone)]
pub struct Region {
    pub kind: RegionKind,
    pub bbox: Rect,
    pub score: f32,
}

/// One cell of a recognised table, in the table image's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TableCell {
    pub row: usize,
    pub col: usize,
    pub row_span: usize,
    pub col_span: usize,
    pub bbox: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableStructure {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<TableCell>,
}

/// Capabilities depend on which model packs are installed.
pub trait PageAnalyzer: Send {
    /// Short description for the log, e.g. "PP-OCRv6 small".
    fn describe(&self) -> String;
    fn can_read_text(&self) -> bool;
    fn can_detect_layout(&self) -> bool;
    fn can_read_tables(&self) -> bool;
    fn can_read_formulas(&self) -> bool;

    /// Reads the text in `image`. `language` (e.g. "hi") picks the matching
    /// recognition model; `None` lets the analyser choose.
    fn read_text(&mut self, image: &RgbImage, language: Option<&str>) -> anyhow::Result<Vec<TextLine>>;
    fn detect_layout(&mut self, image: &RgbImage) -> anyhow::Result<Vec<Region>>;
    /// Structure of the table shown in `image` (a crop of one table).
    fn read_table(&mut self, image: &RgbImage) -> anyhow::Result<Option<TableStructure>>;
    /// LaTeX for the formula shown in `image` (a crop of one formula).
    fn read_formula(&mut self, image: &RgbImage) -> anyhow::Result<Option<String>>;
}
