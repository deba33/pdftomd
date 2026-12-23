//! Applies image analysis (OCR, layout regions, tables, formulas) to a page.
//!
//! The page is rendered to an image; results come back in image pixels and
//! are converted to page points (`pixel / scale`).

use image::{DynamicImage, RgbImage};
use pdfium_render::prelude::*;

use crate::analysis::{PageAnalyzer, Region, RegionKind, TableStructure, TextLine};
use crate::extract::{ImageItem, Line, PageContent, SpecialBlock, SpecialKind, Word};
use crate::geometry::Rect;

/// Longest side of the image rendered for analysis, in pixels.
const MAX_SIDE: f32 = 3500.0;
/// Rendering resolution for analysis, in dots per inch.
const ANALYSIS_DPI: f32 = 200.0;

/// A page rendered for analysis.
pub struct PageImage {
    pub image: RgbImage,
    /// Pixels per PDF point.
    pub scale: f32,
}

impl PageImage {
    pub fn to_points(&self, r: &Rect) -> Rect {
        Rect::new(r.x0 / self.scale, r.y0 / self.scale, r.x1 / self.scale, r.y1 / self.scale)
    }

    pub fn to_pixels(&self, r: &Rect) -> Rect {
        Rect::new(r.x0 * self.scale, r.y0 * self.scale, r.x1 * self.scale, r.y1 * self.scale)
    }

    /// Crops a box given in page points, with `margin` points around it.
    pub fn crop_points(&self, r: &Rect, margin: f32) -> Option<RgbImage> {
        let p = self.to_pixels(r);
        let m = margin * self.scale;
        let (w, h) = (self.image.width() as f32, self.image.height() as f32);
        let x0 = (p.x0 - m).clamp(0.0, w);
        let y0 = (p.y0 - m).clamp(0.0, h);
        let x1 = (p.x1 + m).clamp(0.0, w);
        let y1 = (p.y1 + m).clamp(0.0, h);
        if x1 - x0 < 4.0 || y1 - y0 < 4.0 {
            return None;
        }
        Some(
            image::imageops::crop_imm(&self.image, x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32).to_image(),
        )
    }
}

/// Renders a page at about 200 dpi, capped at [`MAX_SIDE`] pixels.
pub fn render_page(page: &PdfPage) -> anyhow::Result<PageImage> {
    let (w, h) = (page.width().value.max(1.0), page.height().value.max(1.0));
    let scale = (ANALYSIS_DPI / 72.0).min(MAX_SIDE / w.max(h));
    let config = PdfRenderConfig::new().set_target_width((w * scale).round() as i32).render_form_data(true);
    let bitmap = page.render_with_config(&config).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let image = bitmap.as_image().map_err(|e| anyhow::anyhow!("{e:?}"))?.to_rgb8();
    let scale = image.width() as f32 / w;
    Ok(PageImage { image, scale })
}

/// Replaces the page's text with OCR results and drops the page-sized scan image.
pub fn apply_ocr(content: &mut PageContent, lines: Vec<TextLine>, page_image: &PageImage) {
    let page_area = content.width * content.height;
    content.images.retain(|img| img.bbox.area() < 0.6 * page_area);
    content.lines.clear();
    content.words.clear();
    for line in lines {
        let text = line.text.trim();
        if text.is_empty() {
            continue;
        }
        let bbox = page_image.to_points(&line.bbox);
        // A detected box hugs the glyphs; the font size is close to its height.
        let font_size = (bbox.height() * 0.85).max(1.0);
        content.words.extend(split_words(text, &bbox));
        content.lines.push(Line::plain(text, bbox, font_size));
    }
    content.ocr = true;
}

/// Approximates word boxes by spreading a line's characters over its width.
fn split_words(text: &str, bbox: &Rect) -> Vec<Word> {
    let total = text.chars().count().max(1) as f32;
    let per_char = bbox.width() / total;
    let mut words = Vec::new();
    let mut offset = 0usize;
    for word in text.split(' ') {
        let len = word.chars().count();
        if len > 0 {
            let x0 = bbox.x0 + offset as f32 * per_char;
            words.push(Word {
                text: word.to_string(),
                bbox: Rect::new(x0, bbox.y0, x0 + len as f32 * per_char, bbox.y1),
            });
        }
        offset += len + 1;
    }
    words
}

/// What layout analysis changed on a page.
#[derive(Debug, Default, Clone, Copy)]
pub struct LayoutReport {
    pub tables: usize,
    pub formulas: usize,
    pub figures: usize,
}

/// Callback for each region being read, for progress display: `(bbox in points, label)`.
pub type FocusFn<'a> = &'a mut dyn FnMut(&Rect, &str);

/// Uses layout regions to mark headings, drop headers and footers, and read
/// tables, formulas and figures.
pub fn apply_layout(
    content: &mut PageContent,
    regions: &[Region],
    page_image: &PageImage,
    analyzer: &mut dyn PageAnalyzer,
    focus: FocusFn,
) -> LayoutReport {
    let mut report = LayoutReport::default();
    let page_area = content.width * content.height;

    for region in regions {
        let bbox = page_image.to_points(&region.bbox);
        match region.kind {
            RegionKind::Header | RegionKind::Footer | RegionKind::PageNumber => {
                content.lines.retain(|l| !contains_center(&bbox, &l.bbox));
            }
            RegionKind::DocTitle | RegionKind::Title => {
                let level = if region.kind == RegionKind::DocTitle { 1 } else { 2 };
                for line in content.lines.iter_mut().filter(|l| contains_center(&bbox, &l.bbox)) {
                    line.heading_hint = Some(level);
                }
            }
            RegionKind::Table => {
                focus(&bbox, "Reading table");
                if let Some((md, cells_box)) = read_table(content, &bbox, page_image, analyzer) {
                    // Text outside the cells (a caption or footer caught in the
                    // region) stays as ordinary text.
                    remove_inside(content, &cells_box);
                    content.special.push(SpecialBlock { bbox: cells_box, kind: SpecialKind::Table(md) });
                    report.tables += 1;
                }
            }
            RegionKind::Formula => {
                focus(&bbox, "Reading formula");
                let latex = if analyzer.can_read_formulas() {
                    page_image.crop_points(&bbox, 2.0).and_then(|crop| analyzer.read_formula(&crop).ok().flatten())
                } else {
                    None
                };
                match latex.filter(|t| !t.trim().is_empty()) {
                    Some(tex) => {
                        remove_inside(content, &bbox);
                        content.special.push(SpecialBlock { bbox, kind: SpecialKind::Formula(tex) });
                        report.formulas += 1;
                    }
                    // OCR of a formula is noise: keep the formula as a picture instead.
                    None if content.ocr => {
                        if let Some(crop) = page_image.crop_points(&bbox, 2.0) {
                            remove_inside(content, &bbox);
                            content.images.push(ImageItem { bbox, image: DynamicImage::ImageRgb8(crop) });
                            report.figures += 1;
                        }
                    }
                    None => {}
                }
            }
            RegionKind::Figure => {
                let covered = content.images.iter().any(|img| overlap_ratio(&bbox, &img.bbox) > 0.5);
                if !covered
                    && bbox.area() < 0.9 * page_area
                    && let Some(crop) = page_image.crop_points(&bbox, 1.0)
                {
                    remove_inside(content, &bbox);
                    content.images.push(ImageItem { bbox, image: DynamicImage::ImageRgb8(crop) });
                    report.figures += 1;
                }
            }
            _ => {}
        }
    }
    report
}

/// Reads a table region: its Markdown and the box covering its cells.
fn read_table(
    content: &PageContent,
    bbox: &Rect,
    page_image: &PageImage,
    analyzer: &mut dyn PageAnalyzer,
) -> Option<(String, Rect)> {
    let margin = 2.0;
    let crop = page_image.crop_points(bbox, margin)?;
    let structure = if analyzer.can_read_tables() { analyzer.read_table(&crop).ok().flatten() } else { None };
    let structure = structure.filter(|s| s.rows > 0 && s.cols > 0 && !s.cells.is_empty())?;

    // Cell boxes are in crop pixels; convert them to page points.
    let origin_x = (bbox.x0 - margin).max(0.0);
    let origin_y = (bbox.y0 - margin).max(0.0);
    let cells_pts: Vec<Rect> = structure
        .cells
        .iter()
        .map(|c| {
            Rect::new(
                origin_x + c.bbox.x0 / page_image.scale,
                origin_y + c.bbox.y0 / page_image.scale,
                origin_x + c.bbox.x1 / page_image.scale,
                origin_y + c.bbox.y1 / page_image.scale,
            )
        })
        .collect();
    let cells_box = cells_pts.iter().skip(1).fold(*cells_pts.first()?, |acc, c| acc.union(c));
    let words: Vec<&Word> = content.words.iter().filter(|w| contains_center(bbox, &w.bbox)).collect();
    let texts = assign_words(&cells_pts, &words);
    let md = table_markdown(&structure, &texts);
    (!md.is_empty()).then_some((md, cells_box))
}

/// Puts each word in the cell that contains its centre (or the nearest cell
/// within half a cell's height), keeping reading order inside the cell. Words
/// farther from every cell are left out.
pub fn assign_words(cells: &[Rect], words: &[&Word]) -> Vec<String> {
    let mut buckets: Vec<Vec<&Word>> = vec![Vec::new(); cells.len()];
    for word in words {
        let (cx, cy) = ((word.bbox.x0 + word.bbox.x1) / 2.0, word.bbox.center_y());
        let best = cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let dx = (c.x0 - cx).max(cx - c.x1).max(0.0);
                let dy = (c.y0 - cy).max(cy - c.y1).max(0.0);
                (i, dx * dx + dy * dy)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, d2)) = best {
            let tolerance = cells[i].height().max(word.bbox.height()) * 0.5;
            if d2 <= tolerance * tolerance {
                buckets[i].push(word);
            }
        }
    }
    buckets
        .into_iter()
        .map(|mut ws| {
            ws.sort_by(|a, b| {
                let same_line = a.bbox.vertical_overlap(&b.bbox) > 0.5 * a.bbox.height().min(b.bbox.height());
                if same_line { a.bbox.x0.total_cmp(&b.bbox.x0) } else { a.bbox.y0.total_cmp(&b.bbox.y0) }
            });
            ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// Renders a table as GFM. Spanned cells keep their text in the first grid
/// cell; the cells they cover stay empty. Rows and columns with no text at
/// all are dropped.
pub fn table_markdown(structure: &TableStructure, texts: &[String]) -> String {
    let mut grid = vec![vec![String::new(); structure.cols]; structure.rows];
    for (cell, text) in structure.cells.iter().zip(texts) {
        if cell.row < structure.rows && cell.col < structure.cols {
            grid[cell.row][cell.col] = text.replace('|', "\\|").replace('\n', " ").trim().to_string();
        }
    }
    grid.retain(|row| row.iter().any(|c| !c.is_empty()));
    let cols = grid.first().map_or(0, Vec::len);
    let keep: Vec<bool> = (0..cols).map(|c| grid.iter().any(|row| !row[c].is_empty())).collect();
    for row in grid.iter_mut() {
        let mut k = keep.iter();
        row.retain(|_| *k.next().unwrap());
    }
    if grid.first().is_none_or(Vec::is_empty) {
        return String::new();
    }
    let mut md = String::new();
    for (r, row) in grid.iter().enumerate() {
        md.push('|');
        for cell in row {
            md.push(' ');
            md.push_str(cell);
            md.push_str(" |");
        }
        md.push('\n');
        if r == 0 {
            md.push('|');
            for _ in row {
                md.push_str(" --- |");
            }
            md.push('\n');
        }
    }
    md.trim_end().to_string()
}

fn contains_center(region: &Rect, r: &Rect) -> bool {
    let (cx, cy) = ((r.x0 + r.x1) / 2.0, r.center_y());
    cx >= region.x0 && cx <= region.x1 && cy >= region.y0 && cy <= region.y1
}

fn overlap_ratio(a: &Rect, b: &Rect) -> f32 {
    let w = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0);
    let h = (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0);
    let smaller = a.area().min(b.area());
    if smaller <= 0.0 { 0.0 } else { w * h / smaller }
}

fn remove_inside(content: &mut PageContent, bbox: &Rect) {
    content.lines.retain(|l| !contains_center(bbox, &l.bbox));
    content.words.retain(|w| !contains_center(bbox, &w.bbox));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::TableCell;

    fn word(text: &str, x0: f32, y0: f32, x1: f32, y1: f32) -> Word {
        Word { text: text.into(), bbox: Rect::new(x0, y0, x1, y1) }
    }

    #[test]
    fn words_fill_their_cells() {
        let cells = vec![
            Rect::new(0.0, 0.0, 50.0, 20.0),
            Rect::new(50.0, 0.0, 100.0, 20.0),
            Rect::new(0.0, 20.0, 50.0, 40.0),
            Rect::new(50.0, 20.0, 100.0, 40.0),
        ];
        let words = [
            word("Region", 5.0, 5.0, 40.0, 15.0),
            word("Revenue", 55.0, 5.0, 95.0, 15.0),
            word("Asia", 5.0, 25.0, 30.0, 35.0),
            word("1.6", 55.0, 25.0, 70.0, 35.0),
            word("B", 72.0, 25.0, 80.0, 35.0),
        ];
        let refs: Vec<&Word> = words.iter().collect();
        let texts = assign_words(&cells, &refs);
        assert_eq!(texts, vec!["Region", "Revenue", "Asia", "1.6 B"]);

        let structure = TableStructure {
            rows: 2,
            cols: 2,
            cells: vec![
                TableCell { row: 0, col: 0, row_span: 1, col_span: 1, bbox: cells[0] },
                TableCell { row: 0, col: 1, row_span: 1, col_span: 1, bbox: cells[1] },
                TableCell { row: 1, col: 0, row_span: 1, col_span: 1, bbox: cells[2] },
                TableCell { row: 1, col: 1, row_span: 1, col_span: 1, bbox: cells[3] },
            ],
        };
        assert_eq!(table_markdown(&structure, &texts), "| Region | Revenue |\n| --- | --- |\n| Asia | 1.6 B |");
    }

    #[test]
    fn empty_columns_and_far_words_are_dropped() {
        let cells = vec![Rect::new(0.0, 0.0, 50.0, 20.0), Rect::new(50.0, 0.0, 100.0, 20.0)];
        let words = [word("Hear", 5.0, 5.0, 30.0, 15.0), word("Footer", 5.0, 80.0, 40.0, 90.0)];
        let refs: Vec<&Word> = words.iter().collect();
        let texts = assign_words(&cells, &refs);
        assert_eq!(texts, vec!["Hear".to_string(), String::new()]);

        let structure = TableStructure {
            rows: 1,
            cols: 2,
            cells: vec![
                TableCell { row: 0, col: 0, row_span: 1, col_span: 1, bbox: cells[0] },
                TableCell { row: 0, col: 1, row_span: 1, col_span: 1, bbox: cells[1] },
            ],
        };
        assert_eq!(table_markdown(&structure, &texts), "| Hear |\n| --- |");
    }

    #[test]
    fn pipes_in_cells_are_escaped() {
        let structure = TableStructure {
            rows: 1,
            cols: 1,
            cells: vec![TableCell { row: 0, col: 0, row_span: 1, col_span: 1, bbox: Rect::default() }],
        };
        assert_eq!(table_markdown(&structure, &["a|b".into()]), "| a\\|b |\n| --- |");
    }

    #[test]
    fn ocr_words_are_spread_over_the_line() {
        let words = split_words("ab cd", &Rect::new(0.0, 0.0, 50.0, 10.0));
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].bbox.x1, 20.0);
        assert_eq!(words[1].bbox.x0, 30.0);
    }
}
