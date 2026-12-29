//! Development tool: render page 1 of a PDF to a PNG.  render_page <in.pdf> <out.png>
fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pdfium = pdftomd_core::pdfium_lib::pdfium()?;
    let doc = pdfium.load_pdf_from_file(&args[0], None).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let page = doc.pages().get(0).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let img = pdftomd_core::recognize::render_page(&page)?;
    img.image.save(&args[1])?;
    println!("{}x{}", img.image.width(), img.image.height());
    Ok(())
}
