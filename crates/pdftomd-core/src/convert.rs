//! End-to-end conversion of a PDF file into Markdown saved beside it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::Context;
use image::DynamicImage;

use crate::analysis::PageAnalyzer;
use crate::extract::{PageContent, extract_page};
use crate::file_ops::markdown_output_path;
use crate::geometry::Rect;
use crate::language::{self, LanguageTally};
use crate::layout::{self, Block};
use crate::markdown::{PageBlocks, render_document};
use crate::model::{ConvertError, ConvertOptions, ConvertOutput, Focus, ImageFormat, OcrMode, Progress, ReadingOrder};
use crate::pdfium_lib::{open_document, pdfium};
use crate::recognize;
use crate::validation::{parse_page_range, validate_pdf_header};

/// How often a Markdown preview of the pages done so far is sent.
const PREVIEW_INTERVAL: Duration = Duration::from_millis(1500);

/// Converts `pdf_path` to Markdown, writing `<name>.md` and `<name>_images/`
/// beside it. `analyzer`, when given, reads scanned pages and finds tables,
/// formulas and figures. `progress` receives status reports; setting `cancel`
/// stops the conversion between steps.
pub fn convert_file(
    pdf_path: &Path,
    options: &ConvertOptions,
    mut analyzer: Option<&mut (dyn PageAnalyzer + '_)>,
    cancel: Arc<AtomicBool>,
    mut progress: impl FnMut(Progress),
) -> Result<ConvertOutput, ConvertError> {
    crate::file_ops::check_file_accessible(pdf_path).map_err(ConvertError::Invalid)?;
    if !validate_pdf_header(pdf_path).map_err(ConvertError::Invalid)? {
        return Err(ConvertError::Invalid("the file is not a PDF".into()));
    }
    let md_path = markdown_output_path(pdf_path).map_err(ConvertError::Invalid)?;
    if md_path.exists() && !options.overwrite {
        return Err(ConvertError::OutputExists(md_path));
    }

    let pdfium = pdfium()?;
    let document = open_document(&pdfium, pdf_path, options.password.as_deref())?;
    let total = document.pages().len() as u32;
    let selected: Vec<u32> = match parse_page_range(&options.page_range, total).map_err(ConvertError::Invalid)? {
        pages if pages.is_empty() => (1..=total).collect(),
        pages => pages,
    };
    progress(Progress::info(format!(
        "Opened {} ({} pages, converting {})",
        file_name(pdf_path),
        total,
        selected.len()
    )));

    let can_ocr = analyzer.as_ref().is_some_and(|a| a.can_read_text());
    let use_layout = options.detect_layout && analyzer.as_ref().is_some_and(|a| a.can_detect_layout());
    if let Some(a) = analyzer.as_ref()
        && (can_ocr || use_layout)
    {
        progress(Progress::info(format!("Using {}", a.describe())));
    }

    let md_name = md_path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let images_dir = images_dir_for(&md_path);
    let images_dir_name = images_dir.file_name().unwrap().to_string_lossy().into_owned();

    let mut pages: Vec<PageContent> = Vec::with_capacity(selected.len());
    let mut pages_without_text = Vec::new();
    let mut ocr_pages = Vec::new();
    let (mut tables, mut formulas) = (0, 0);
    let mut last_preview = Instant::now();
    let mut languages = LanguageTally::default();

    for (done, &number) in selected.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(ConvertError::Cancelled);
        }
        let page = document
            .pages()
            .get((number - 1) as _)
            .map_err(|e| anyhow::anyhow!("{e:?}"))
            .with_context(|| format!("reading page {number}"))?;
        let mut content = extract_page(&document, &page, number, true)
            .map_err(|e| anyhow::anyhow!("{e:?}"))
            .with_context(|| format!("extracting page {number}"))?;

        let needs_ocr = match options.ocr_mode {
            OcrMode::Off => false,
            OcrMode::Always => true,
            OcrMode::Auto => content.is_image_only(),
        };
        let run_ocr = needs_ocr && can_ocr;
        if needs_ocr && !can_ocr {
            pages_without_text.push(number);
        }

        if let (Some(analyzer), true) = (analyzer.as_deref_mut(), run_ocr || use_layout) {
            let page_image = recognize::render_page(&page).with_context(|| format!("rendering page {number}"))?;
            let full = Rect::new(0.0, 0.0, 1.0, 1.0);
            if run_ocr {
                progress(focus_progress(number, full, "Reading text"));
                match analyzer.read_text(&page_image.image, options.language.as_deref()) {
                    Ok(lines) => {
                        recognize::apply_ocr(&mut content, lines, &page_image);
                        ocr_pages.push(number);
                    }
                    Err(err) => progress(Progress::warning(format!("OCR failed on page {number}: {err:#}"))),
                }
            }
            if use_layout && !cancel.load(Ordering::Relaxed) {
                progress(focus_progress(number, full, "Detecting layout"));
                match analyzer.detect_layout(&page_image.image) {
                    Ok(regions) => {
                        let (w, h) = (content.width, content.height);
                        let mut focus = |bbox: &Rect, label: &str| {
                            let normalized = Rect::new(bbox.x0 / w, bbox.y0 / h, bbox.x1 / w, bbox.y1 / h);
                            progress(focus_progress(number, normalized, label));
                        };
                        let report = recognize::apply_layout(&mut content, &regions, &page_image, analyzer, &mut focus);
                        tables += report.tables;
                        formulas += report.formulas;
                        if report.tables + report.formulas > 0 {
                            progress(Progress::info(format!(
                                "Page {number}: {} table{} and {} formula{} recognised",
                                report.tables,
                                if report.tables == 1 { "" } else { "s" },
                                report.formulas,
                                if report.formulas == 1 { "" } else { "s" },
                            )));
                        }
                    }
                    Err(err) => {
                        progress(Progress::warning(format!("Layout analysis failed on page {number}: {err:#}")))
                    }
                }
            }
        }

        let page_text: String = content.lines.iter().map(|l| l.text()).collect::<Vec<_>>().join(" ");
        if let Some(changed) = language::detect(&page_text).and_then(|l| languages.add(l)) {
            progress(Progress {
                language: Some(changed.name.to_string()),
                ..Progress::info(format!("Language: {}", changed.name))
            });
        }
        pages.push(content);
        let mut report = Progress {
            pages: Some((done as u32 + 1, selected.len() as u32)),
            found: Some((tables, formulas)),
            ..Progress::info(if run_ocr {
                format!("Read page {number} with OCR")
            } else {
                format!("Read page {number}")
            })
        };
        let is_last = done + 1 == selected.len();
        if !is_last && last_preview.elapsed() >= PREVIEW_INTERVAL {
            report.preview =
                Some(render_pages(&mut pages, options.reading_order, options.image_format, &images_dir_name).into());
            last_preview = Instant::now();
        }
        progress(report);
    }

    if !pages_without_text.is_empty() && options.ocr_mode != OcrMode::Off {
        progress(Progress::warning(format!(
            "{} page(s) have no text layer ({}). Install the OCR models to read them; their page images are exported instead.",
            pages_without_text.len(),
            join_numbers(&pages_without_text)
        )));
    }

    if let Some(lang) = languages.top() {
        let (share, detected) = languages.share();
        progress(Progress::info(format!("Language: {} ({share} of {detected} pages)", lang.name)));
    }

    // Save images, then lay out and write the Markdown.
    let mut image_count = 0;
    for page in &pages {
        for (i, item) in page.images.iter().enumerate() {
            let name = image_name(page.number, i, options.image_format);
            match save_image(&item.image, &images_dir.join(&name), options.image_format) {
                Ok(()) => image_count += 1,
                Err(err) => progress(Progress::warning(format!("Could not save image {name}: {err:#}"))),
            }
        }
    }
    let markdown = render_pages(&mut pages, options.reading_order, options.image_format, &images_dir_name);
    fs::write(&md_path, &markdown).with_context(|| format!("writing {}", md_path.display()))?;
    progress(Progress::info(format!(
        "Saved {md_name}{}",
        if image_count > 0 { format!(" and {image_count} image(s)") } else { String::new() }
    )));

    Ok(ConvertOutput { markdown_path: md_path, markdown, image_count, pages_without_text, ocr_pages, tables, formulas })
}

/// Pages that look scanned (no text layer, an image covering the page), so the
/// UI can offer OCR before converting.
pub fn scan_for_image_pages(
    pdf_path: &Path,
    password: Option<&str>,
    page_range: &str,
) -> Result<Vec<u32>, ConvertError> {
    let pdfium = pdfium()?;
    let document = open_document(&pdfium, pdf_path, password)?;
    let total = document.pages().len() as u32;
    let selected: Vec<u32> = match parse_page_range(page_range, total).map_err(ConvertError::Invalid)? {
        pages if pages.is_empty() => (1..=total).collect(),
        pages => pages,
    };
    let mut found = Vec::new();
    for number in selected {
        let Ok(page) = document.pages().get((number - 1) as _) else { continue };
        if let Ok(content) = extract_page(&document, &page, number, true)
            && content.is_image_only()
        {
            found.push(number);
        }
    }
    Ok(found)
}

/// Lays out every page and renders the document. Image links follow the names
/// used when saving.
fn render_pages(pages: &mut [PageContent], order: ReadingOrder, format: ImageFormat, images_dir_name: &str) -> String {
    layout::remove_running_headers(pages);
    let stats = layout::document_stats(pages);
    let laid_out: Vec<(Vec<Block>, Vec<Option<String>>, u32)> = pages
        .iter()
        .map(|page| {
            let blocks = layout::layout_page(page, &stats, order);
            let links = (0..page.images.len())
                .map(|i| Some(format!("{images_dir_name}/{}", image_name(page.number, i, format))))
                .collect();
            (blocks, links, page.number)
        })
        .collect();
    let page_blocks: Vec<PageBlocks> = laid_out
        .iter()
        .map(|(blocks, links, number)| PageBlocks { blocks, image_links: links, page_number: *number })
        .collect();
    render_document(&page_blocks)
}

fn focus_progress(page: u32, bbox: Rect, label: &str) -> Progress {
    Progress {
        focus: Some(Focus { page, bbox, label: label.to_string() }),
        ..Progress::info(format!("Page {page}: {label}"))
    }
}

fn image_name(page: u32, index: usize, format: ImageFormat) -> String {
    format!("page{page:03}_img{:02}.{}", index + 1, format.extension())
}

/// `report.md` → `report_images`.
pub fn images_dir_for(md_path: &Path) -> PathBuf {
    let stem = md_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    md_path.with_file_name(format!("{stem}_images"))
}

fn save_image(image: &DynamicImage, path: &Path, format: ImageFormat) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    match format {
        ImageFormat::Png => image.save_with_format(path, image::ImageFormat::Png)?,
        ImageFormat::Jpeg => {
            DynamicImage::ImageRgb8(image.to_rgb8()).save_with_format(path, image::ImageFormat::Jpeg)?
        }
    }
    Ok(())
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn join_numbers(numbers: &[u32]) -> String {
    let shown: Vec<String> = numbers.iter().take(10).map(u32::to_string).collect();
    let more = if numbers.len() > 10 { ", …" } else { "" };
    format!("pages {}{more}", shown.join(", "))
}
