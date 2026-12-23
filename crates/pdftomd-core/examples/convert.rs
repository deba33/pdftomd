//! Development CLI: `cargo run -p pdftomd-core --example convert -- <file.pdf> [pages]`
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pdftomd_core::{ConvertOptions, convert_file};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: convert <file.pdf> [pages]");
    let options = ConvertOptions { page_range: args.next().unwrap_or_default(), overwrite: true, ..Default::default() };
    let start = std::time::Instant::now();
    let out =
        convert_file(path.as_ref(), &options, None, Arc::new(AtomicBool::new(false)), |p: pdftomd_core::Progress| {
            if p.pages.is_none() {
                eprintln!("[{:?}] {}", p.level, p.message);
            }
        })?;
    eprintln!("done in {:.2?}: {} chars, {} images", start.elapsed(), out.markdown.len(), out.image_count);
    Ok(())
}
