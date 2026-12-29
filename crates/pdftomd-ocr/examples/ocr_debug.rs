//! Development tool: OCR page 1 with each recogniser.  ocr_debug <in.pdf>
use pdftomd_core::analysis::PageAnalyzer;
fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).unwrap();
    let pdfium = pdftomd_core::pdfium_lib::pdfium()?;
    let doc = pdfium.load_pdf_from_file(&path, None).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let img = pdftomd_core::recognize::render_page(&doc.pages().get(0).map_err(|e| anyhow::anyhow!("{e:?}"))?)?;
    let mut engine = pdftomd_ocr::OcrEngine::new(&pdftomd_ocr::models_dir());
    engine.set_acceleration(pdftomd_ocr::Acceleration::CpuOnly);
    for lang in [
        Some("en"),
        Some("ru"),
        Some("bg"),
        Some("de"),
        Some("hi"),
        Some("ar"),
        Some("ko"),
        Some("el"),
        Some("th"),
        Some("ta"),
        Some("te"),
        None,
    ] {
        let lines = engine.read_text(&img.image, lang)?;
        println!(
            "{lang:?}: {:?}",
            lines.iter().map(|l| (l.text.as_str(), (l.confidence * 100.0) as u32)).collect::<Vec<_>>()
        );
    }
    Ok(())
}
