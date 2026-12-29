//! OCR, layout, table and formula recognition with ONNX models, for pdftomd.
//!
//! Models are downloaded on demand (see [`catalog`] and [`download`]) and run
//! on the CPU with ONNX Runtime. [`OcrEngine`] implements the core crate's
//! `PageAnalyzer`.

pub mod catalog;
pub mod det;
pub mod device;
pub mod download;
pub mod engine;
pub mod formula;
pub mod layout;
pub mod rec;
pub mod session;
pub mod table;
pub mod tess;

pub use catalog::{Language, LanguageSupport, Pack, TessModel, models_dir};
pub use device::{Acceleration, Device, gpu_name};
pub use engine::OcrEngine;
