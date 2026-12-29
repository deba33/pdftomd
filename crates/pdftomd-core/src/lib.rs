//! PDF to Markdown conversion engine.
//!
//! Digital PDFs are read through PDFium's text layer: characters are grouped
//! into lines, put into reading order with a recursive XY-cut, grouped into
//! headings, paragraphs, lists and code, and rendered as Markdown. Embedded
//! images are saved beside the Markdown file.

pub mod analysis;
pub mod convert;
pub mod extract;
pub mod file_ops;
pub mod geometry;
pub mod language;
pub mod layout;
pub mod markdown;
pub mod model;
pub mod pdfium_lib;
pub mod recognize;
pub mod render;
pub mod validation;

pub use convert::{convert_file, scan_for_image_pages};
pub use model::*;
pub use render::{DocumentInfo, PageRenderer, RenderedPage};
