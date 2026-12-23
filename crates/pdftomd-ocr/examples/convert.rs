//! Command-line conversion with OCR, layout, tables and formulas.
//!   cargo run --release -p pdftomd-ocr --example convert -- <file.pdf> [--pages 1-5] [--ocr auto|always|off] [--no-layout] [--cpu]
//! Writes <file>.md beside the PDF, replacing it. Models come from PDFTOMD_MODELS_DIR
//! or %LOCALAPPDATA%\PDF2MD\models (download them with the `models` example or the app).
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pdftomd_core::analysis::PageAnalyzer;
use pdftomd_core::{ConvertOptions, OcrMode, convert_file};
use pdftomd_ocr::{OcrEngine, models_dir};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let path =
        args.next().expect("usage: convert <file.pdf> [--pages 1-5] [--ocr auto|always|off] [--no-layout] [--cpu]");
    let mut options = ConvertOptions { overwrite: true, ..Default::default() };
    let mut cpu_only = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--pages" => options.page_range = args.next().unwrap_or_default(),
            "--ocr" => {
                options.ocr_mode = match args.next().as_deref() {
                    Some("always") => OcrMode::Always,
                    Some("off") => OcrMode::Off,
                    _ => OcrMode::Auto,
                }
            }
            "--no-layout" => options.detect_layout = false,
            "--cpu" => cpu_only = true,
            other => anyhow::bail!("unknown argument {other}"),
        }
    }
    let mut engine = OcrEngine::new(&models_dir());
    if cpu_only {
        engine.set_acceleration(pdftomd_ocr::Acceleration::CpuOnly);
    }
    eprintln!("models: {}", engine.describe());
    let start = std::time::Instant::now();
    let out = convert_file(path.as_ref(), &options, Some(&mut engine), Arc::new(AtomicBool::new(false)), |p| {
        if p.pages.is_none() && p.focus.is_none() {
            eprintln!("[{:?}] {}", p.level, p.message);
        }
    })?;
    eprintln!(
        "done in {:.2?}: {} chars, {} images, {} OCR pages, {} tables, {} formulas",
        start.elapsed(),
        out.markdown.len(),
        out.image_count,
        out.ocr_pages.len(),
        out.tables,
        out.formulas
    );
    Ok(())
}
