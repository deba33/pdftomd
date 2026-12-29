//! Integration tests that run the real models on generated PDFs.
//!
//! They need the model packs in `PDFTOMD_MODELS_DIR` or `target/test-models`
//! (`cargo run -p pdftomd-ocr --example models -- download text layout math`)
//! and skip with a message when a pack is missing.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use image::DynamicImage;
use pdfium_render::prelude::*;
use pdftomd_core::analysis::{PageAnalyzer, RegionKind};
use pdftomd_core::pdfium_lib::pdfium;
use pdftomd_core::recognize::render_page;
use pdftomd_core::{ConvertOptions, OcrMode, convert_file};
use pdftomd_ocr::OcrEngine;
use pdftomd_ocr::catalog::{Pack, is_installed};

fn models() -> PathBuf {
    std::env::var_os("PDFTOMD_MODELS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-models"))
}

fn engine_with(pack: Pack) -> Option<OcrEngine> {
    let dir = models();
    if !is_installed(&dir, pack) {
        eprintln!("skipped: {pack:?} models not installed in {}", dir.display());
        return None;
    }
    Some(OcrEngine::new(&dir))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("pdftomd-ocr-tests");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn pt(v: f32) -> PdfPoints {
    PdfPoints::new(v)
}

/// A page of plain text in Helvetica.
fn write_text_pdf(path: &Path) {
    let pdfium = pdfium().unwrap();
    let mut doc = pdfium.create_new_pdf().unwrap();
    let font = doc.fonts_mut().helvetica();
    let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
    let objects = page.objects_mut();
    objects.create_text_object(pt(72.0), pt(720.0), "Hello OCR World", font, pt(28.0)).unwrap();
    objects
        .create_text_object(pt(72.0), pt(670.0), "The quick brown fox jumps over the lazy dog.", font, pt(14.0))
        .unwrap();
    objects
        .create_text_object(pt(72.0), pt(648.0), "Scanned pages become searchable Markdown.", font, pt(14.0))
        .unwrap();
    drop(page);
    doc.save_to_file(path).unwrap();
}

/// A report page with a heading, a paragraph and a ruled 4×3 table.
fn write_table_pdf(path: &Path) {
    let pdfium = pdfium().unwrap();
    let mut doc = pdfium.create_new_pdf().unwrap();
    let font = doc.fonts_mut().helvetica();
    let bold = doc.fonts_mut().helvetica_bold();
    let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
    let objects = page.objects_mut();
    objects.create_text_object(pt(72.0), pt(760.0), "Quarterly results", bold, pt(20.0)).unwrap();
    objects
        .create_text_object(pt(72.0), pt(730.0), "Revenue grew in every region during the quarter.", font, pt(12.0))
        .unwrap();
    let rows =
        [["Region", "Revenue", "Growth"], ["Asia", "1.6", "24%"], ["Europe", "1.4", "12%"], ["America", "2.1", "9%"]];
    let (left, top, col_w, row_h) = (72.0, 690.0, 140.0, 28.0);
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            let f = if r == 0 { bold } else { font };
            objects
                .create_text_object(
                    pt(left + c as f32 * col_w + 8.0),
                    pt(top - (r as f32 + 1.0) * row_h + 9.0),
                    *cell,
                    f,
                    pt(12.0),
                )
                .unwrap();
        }
    }
    let black = PdfColor::new(0, 0, 0, 255);
    for r in 0..=rows.len() {
        let y = top - r as f32 * row_h;
        objects.create_path_object_line(pt(left), pt(y), pt(left + 3.0 * col_w), pt(y), black, pt(1.0)).unwrap();
    }
    for c in 0..=3 {
        let x = left + c as f32 * col_w;
        objects
            .create_path_object_line(pt(x), pt(top), pt(x), pt(top - rows.len() as f32 * row_h), black, pt(1.0))
            .unwrap();
    }
    objects.create_text_object(pt(72.0), pt(540.0), "Figures are in billions of dollars.", font, pt(12.0)).unwrap();
    drop(page);
    doc.save_to_file(path).unwrap();
}

/// A PDF whose only page is a picture of `source`'s first page: a "scan".
fn write_scanned_pdf(source: &Path, path: &Path) {
    let pdfium = pdfium().unwrap();
    let src = pdfium.load_pdf_from_file(source, None).unwrap();
    let rendered = render_page(&src.pages().get(0).unwrap()).unwrap();
    let mut doc = pdfium.create_new_pdf().unwrap();
    let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
    let (w, h) = (page.width(), page.height());
    page.objects_mut()
        .create_image_object(pt(0.0), pt(0.0), &DynamicImage::ImageRgb8(rendered.image), Some(w), Some(h))
        .unwrap();
    drop(page);
    doc.save_to_file(path).unwrap();
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

#[test]
fn reads_text_from_a_rendered_page() {
    let Some(mut engine) = engine_with(Pack::Text) else { return };
    let pdf = scratch("text.pdf");
    write_text_pdf(&pdf);
    let pdfium = pdfium().unwrap();
    let doc = pdfium.load_pdf_from_file(&pdf, None).unwrap();
    let image = render_page(&doc.pages().get(0).unwrap()).unwrap();
    let lines = engine.read_text(&image.image, None).unwrap();
    let all: String = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
    println!("{all}");
    assert!(squash(&all).contains("helloocrworld"), "{all}");
    assert!(squash(&all).contains("quickbrownfoxjumpsoverthelazydog"), "{all}");
    assert!(lines.iter().all(|l| l.confidence > 0.5));
}

#[test]
fn converts_a_scanned_pdf_with_ocr() {
    let Some(mut engine) = engine_with(Pack::Text) else { return };
    let text = scratch("scan-source.pdf");
    write_text_pdf(&text);
    let scan = scratch("scan.pdf");
    write_scanned_pdf(&text, &scan);

    let options =
        ConvertOptions { overwrite: true, ocr_mode: OcrMode::Auto, detect_layout: false, ..Default::default() };
    let out = convert_file(&scan, &options, Some(&mut engine), Arc::new(AtomicBool::new(false)), |_| {}).unwrap();
    println!("{}", out.markdown);
    assert_eq!(out.ocr_pages, vec![1]);
    assert!(out.pages_without_text.is_empty());
    assert_eq!(out.image_count, 0, "the page-sized scan is replaced by its text");
    assert!(squash(&out.markdown).contains("helloocrworld"));
    assert!(squash(&out.markdown).contains("searchablemarkdown"));
}

#[test]
fn finds_and_reads_a_table() {
    let Some(mut engine) = engine_with(Pack::Layout) else { return };
    let pdf = scratch("table.pdf");
    write_table_pdf(&pdf);

    let pdfium = pdfium().unwrap();
    let doc = pdfium.load_pdf_from_file(&pdf, None).unwrap();
    let image = render_page(&doc.pages().get(0).unwrap()).unwrap();
    let regions = engine.detect_layout(&image.image).unwrap();
    println!("{regions:#?}");
    assert!(regions.iter().any(|r| r.kind == RegionKind::Table), "no table region");
    drop(doc);

    let options = ConvertOptions { overwrite: true, ..Default::default() };
    let out = convert_file(&pdf, &options, Some(&mut engine), Arc::new(AtomicBool::new(false)), |_| {}).unwrap();
    println!("{}", out.markdown);
    assert_eq!(out.tables, 1);
    let table: Vec<&str> = out.markdown.lines().filter(|l| l.starts_with('|')).collect();
    assert!(table.len() >= 5, "header, separator and 3 rows: {table:?}");
    assert!(table[0].contains("Region") && table[0].contains("Revenue"), "{table:?}");
    assert!(table.iter().any(|l| l.contains("Asia") && l.contains("1.6") && l.contains("24%")), "{table:?}");
    assert!(out.markdown.contains("Quarterly results"));
}

#[test]
fn reads_a_formula() {
    let Some(mut engine) = engine_with(Pack::Math) else { return };
    let pdf = scratch("formula.pdf");
    {
        let pdfium = pdfium().unwrap();
        let mut doc = pdfium.create_new_pdf().unwrap();
        let font = doc.fonts_mut().times_italic();
        let roman = doc.fonts_mut().times_roman();
        let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
        let objects = page.objects_mut();
        objects.create_text_object(pt(100.0), pt(700.0), "E", font, pt(36.0)).unwrap();
        objects.create_text_object(pt(128.0), pt(700.0), "=", roman, pt(36.0)).unwrap();
        objects.create_text_object(pt(158.0), pt(700.0), "mc", font, pt(36.0)).unwrap();
        objects.create_text_object(pt(200.0), pt(718.0), "2", roman, pt(22.0)).unwrap();
        drop(page);
        doc.save_to_file(&pdf).unwrap();
    }
    let pdfium = pdfium().unwrap();
    let doc = pdfium.load_pdf_from_file(&pdf, None).unwrap();
    let page_image = render_page(&doc.pages().get(0).unwrap()).unwrap();
    // The formula sits around x 100–215, y 100–150 from the top, in points.
    let crop = page_image.crop_points(&pdftomd_core::geometry::Rect::new(92.0, 108.0, 222.0, 152.0), 4.0).unwrap();
    let latex = engine.read_formula(&crop).unwrap().unwrap_or_default();
    println!("{latex}");
    let s = squash(&latex);
    assert!(s.contains("e=mc"), "{latex}");
    assert!(s.contains('2'), "{latex}");
}

#[test]
fn gpu_and_cpu_read_the_same_text() {
    use pdftomd_ocr::{Acceleration, Device, gpu_name};
    let Some(mut cpu) = engine_with(Pack::Text) else { return };
    let Some(name) = gpu_name() else {
        eprintln!("skipped: no DirectX 12 GPU on this machine");
        return;
    };
    cpu.set_acceleration(Acceleration::CpuOnly);
    let mut gpu = OcrEngine::new(&models());
    gpu.set_acceleration(Acceleration::Auto);

    let pdf = scratch("gpu-text.pdf");
    write_text_pdf(&pdf);
    let pdfium = pdfium().unwrap();
    let doc = pdfium.load_pdf_from_file(&pdf, None).unwrap();
    let image = render_page(&doc.pages().get(0).unwrap()).unwrap();

    let t = std::time::Instant::now();
    let on_cpu = cpu.read_text(&image.image, None).unwrap();
    let cpu_time = t.elapsed();
    let _ = gpu.read_text(&image.image, None).unwrap(); // first run compiles GPU kernels
    let t = std::time::Instant::now();
    let on_gpu = gpu.read_text(&image.image, None).unwrap();
    let gpu_time = t.elapsed();
    println!("{name}: CPU {cpu_time:?}, GPU {gpu_time:?} ({})", gpu.describe());

    assert_eq!(cpu.device(), Some(Device::Cpu));
    assert_eq!(gpu.device(), Some(Device::Gpu), "DirectML session was not created on {name}");
    let text = |lines: &[pdftomd_core::analysis::TextLine]| {
        lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(squash(&text(&on_cpu)), squash(&text(&on_gpu)));
}

#[test]
fn cpu_only_never_uses_the_gpu() {
    use pdftomd_ocr::{Acceleration, Device};
    let Some(mut engine) = engine_with(Pack::Text) else { return };
    engine.set_acceleration(Acceleration::CpuOnly);
    let image = image::RgbImage::from_pixel(400, 100, image::Rgb([255, 255, 255]));
    engine.read_text(&image, None).unwrap();
    assert_eq!(engine.device(), Some(Device::Cpu));
    assert_eq!(engine.device_label(), "CPU");
}

/// A scan of Russian text set in Arial (shipped with Windows).
fn write_russian_scan(path: &Path) -> bool {
    let font_path = Path::new(r"C:\Windows\Fonts\arial.ttf");
    if !font_path.exists() {
        return false;
    }
    let source = scratch("russian-source.pdf");
    {
        let pdfium = pdfium().unwrap();
        let mut doc = pdfium.create_new_pdf().unwrap();
        let font = doc.fonts_mut().load_true_type_from_file(font_path, true).unwrap();
        let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
        let lines = [
            "Москва является столицей России.",
            "Это один из крупнейших городов мира",
            "по численности населения и площади.",
        ];
        for (i, line) in lines.iter().enumerate() {
            page.objects_mut()
                .create_text_object(pt(72.0), pt(720.0 - i as f32 * 30.0), *line, font, pt(18.0))
                .unwrap();
        }
        drop(page);
        doc.save_to_file(&source).unwrap();
    }
    write_scanned_pdf(&source, path);
    true
}

#[test]
fn reads_and_detects_russian() {
    let Some(mut engine) = engine_with(Pack::Text) else { return };
    let scan = scratch("russian-scan.pdf");
    if !write_russian_scan(&scan) {
        eprintln!("skipped: Arial not found");
        return;
    }
    let mut languages = Vec::new();
    let options = ConvertOptions { overwrite: true, detect_layout: false, ..Default::default() };
    let out = convert_file(&scan, &options, Some(&mut engine), Arc::new(AtomicBool::new(false)), |p| {
        languages.extend(p.language);
    })
    .unwrap();
    println!("{}\nlanguages: {languages:?}", out.markdown);
    assert!(squash(&out.markdown).contains("москва"), "{}", out.markdown);
    assert_eq!(languages, vec!["Russian".to_string()]);

    // Forcing Russian uses the East Slavic pack when it is installed.
    if is_installed(&models(), Pack::Eslav) {
        let pdfium = pdfium().unwrap();
        let doc = pdfium.load_pdf_from_file(&scan, None).unwrap();
        let image = render_page(&doc.pages().get(0).unwrap()).unwrap();
        let lines = engine.read_text(&image.image, Some("ru")).unwrap();
        let text: String = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
        println!("eslav: {text}");
        assert!(squash(&text).contains("москва"), "{text}");
    }
}

#[test]
fn reads_bengali_with_tesseract() {
    let Some(mut engine) = engine_with(Pack::Text) else { return };
    let bengali = Pack::Tesseract(pdftomd_ocr::TessModel::Bengali);
    if !is_installed(&models(), bengali) {
        eprintln!("skipped: the Bengali Tesseract model is not installed in {}", models().display());
        return;
    }
    let page = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/bengali-page.png")).unwrap().to_rgb8();
    let read = |engine: &mut OcrEngine, language| {
        let lines = engine.read_text(&page, language).unwrap();
        lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
    };

    let chosen = read(&mut engine, Some("bn"));
    println!("bn:\n{chosen}");
    assert_eq!(engine.last_pack(), Some(bengali));
    for words in ["আমার সোনার বাংলা", "তোমার আকাশ", "বাঁশি"] {
        assert!(chosen.contains(words), "missing {words}:\n{chosen}");
    }

    // On Auto the Tesseract model wins: the other models cannot read Bengali.
    let auto = read(&mut engine, None);
    assert_eq!(engine.last_pack(), Some(bengali), "{auto}");
    assert!(auto.contains("সোনার বাংলা"), "{auto}");
}
