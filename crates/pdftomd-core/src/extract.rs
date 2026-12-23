//! Reads the text layer and embedded images of a page into lines and image items.

use image::DynamicImage;
use pdfium_render::prelude::*;

use crate::geometry::Rect;

/// Character style relevant to Markdown output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

/// A run of characters on one line that share a style.
#[derive(Debug, Clone)]
pub struct Span {
    pub text: String,
    pub style: Style,
    pub font_size: f32,
}

/// One line of text (or a line fragment separated by a wide gap).
#[derive(Debug, Clone)]
pub struct Line {
    pub spans: Vec<Span>,
    pub bbox: Rect,
    /// Font size used by most characters in the line.
    pub font_size: f32,
    baseline: f32,
    /// Heading level suggested by layout analysis.
    pub heading_hint: Option<u8>,
}

impl Line {
    /// A single-style line, e.g. one read by OCR.
    pub fn plain(text: impl Into<String>, bbox: Rect, font_size: f32) -> Self {
        Self {
            spans: vec![Span { text: text.into(), style: Style::default(), font_size }],
            bbox,
            font_size,
            baseline: bbox.y1,
            heading_hint: None,
        }
    }

    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }

    pub fn char_count(&self) -> usize {
        self.spans.iter().map(|s| s.text.chars().filter(|c| !c.is_whitespace()).count()).sum()
    }

    pub fn is_mono(&self) -> bool {
        self.spans.iter().filter(|s| !s.text.trim().is_empty()).all(|s| s.style.mono)
    }

    pub fn is_bold(&self) -> bool {
        self.spans.iter().filter(|s| !s.text.trim().is_empty()).all(|s| s.style.bold)
    }
}

/// An image placed on the page.
pub struct ImageItem {
    pub bbox: Rect,
    pub image: DynamicImage,
}

/// A word of the text layer, used to fill table cells.
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub bbox: Rect,
}

/// Content recognised from the page image that replaces the text inside its box.
#[derive(Debug, Clone)]
pub enum SpecialKind {
    /// A table already rendered as Markdown.
    Table(String),
    /// A display formula as LaTeX.
    Formula(String),
}

#[derive(Debug, Clone)]
pub struct SpecialBlock {
    pub bbox: Rect,
    pub kind: SpecialKind,
}

/// Everything extracted from one page.
pub struct PageContent {
    /// 1-based page number.
    pub number: u32,
    pub width: f32,
    pub height: f32,
    pub lines: Vec<Line>,
    pub words: Vec<Word>,
    pub images: Vec<ImageItem>,
    pub special: Vec<SpecialBlock>,
    /// True when the text came from OCR.
    pub ocr: bool,
}

impl PageContent {
    pub fn glyph_count(&self) -> usize {
        self.lines.iter().map(Line::char_count).sum()
    }

    /// True when the page has (almost) no text but an image covering most of it:
    /// a scan or a photographed page.
    pub fn is_image_only(&self) -> bool {
        let page_area = self.width * self.height;
        let image_area: f32 = self.images.iter().map(|i| i.bbox.area()).sum();
        self.glyph_count() < 10 && page_area > 0.0 && image_area / page_area > 0.4
    }
}

struct Glyph {
    ch: char,
    bbox: Rect,
    baseline: f32,
    size: f32,
    style: Style,
}

/// Extracts lines and images from a page.
pub fn extract_page(
    document: &PdfDocument,
    page: &PdfPage,
    number: u32,
    with_images: bool,
) -> Result<PageContent, PdfiumError> {
    let width = page.width().value;
    let height = page.height().value;

    let glyphs = read_glyphs(page, height)?;
    let words = words_from_glyphs(&glyphs);
    let lines = merge_fragments(build_fragments(glyphs));

    let mut images = Vec::new();
    if with_images {
        for object in page.objects().iter() {
            collect_images(document, &object, height, &mut images);
        }
    }

    Ok(PageContent { number, width, height, lines, words, images, special: Vec::new(), ocr: false })
}

/// Groups glyphs into words: runs without spaces on one baseline.
fn words_from_glyphs(glyphs: &[Glyph]) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut current: Option<(Word, f32, f32)> = None; // word, baseline, size
    for g in glyphs {
        let joins = current.as_ref().is_some_and(|(w, baseline, size)| {
            let size = size.max(g.size).max(1.0);
            let gap = g.bbox.x0 - w.bbox.x1;
            !g.ch.is_whitespace()
                && (g.baseline - baseline).abs() < 0.4 * size
                && gap > -0.5 * size
                && gap < 0.25 * size
        });
        if joins {
            let (w, _, _) = current.as_mut().unwrap();
            w.text.push(g.ch);
            w.bbox = w.bbox.union(&g.bbox);
            continue;
        }
        words.extend(current.take().map(|(w, _, _)| w));
        if !g.ch.is_whitespace() {
            current = Some((Word { text: g.ch.to_string(), bbox: g.bbox }, g.baseline, g.size));
        }
    }
    words.extend(current.map(|(w, _, _)| w));
    words
}

fn read_glyphs(page: &PdfPage, page_height: f32) -> Result<Vec<Glyph>, PdfiumError> {
    let text = page.text()?;
    let mut glyphs = Vec::new();
    let mut last_font: Option<(String, Style)> = None;

    for ch in text.chars().iter() {
        let Some(c) = ch.unicode_char() else { continue };
        if c == '\r' || c == '\n' || c == '\u{fffe}' || c == '\u{2}' {
            continue;
        }
        let Ok(bounds) = ch.loose_bounds() else { continue };
        let size = ch.scaled_font_size().value;
        let bbox = Rect::new(
            bounds.left().value,
            page_height - bounds.top().value,
            bounds.right().value,
            page_height - bounds.bottom().value,
        );
        let baseline = ch.origin_y().map(|y| page_height - y.value).unwrap_or(bbox.y1);

        let name = ch.font_name();
        let style = match &last_font {
            Some((last, style)) if *last == name => *style,
            _ => {
                let style = font_style(&ch, &name);
                last_font = Some((name, style));
                style
            }
        };

        glyphs.push(Glyph { ch: normalize_char(c), bbox, baseline, size, style });
    }
    Ok(glyphs)
}

fn font_style(ch: &PdfPageTextChar, name: &str) -> Style {
    let lower = name.to_ascii_lowercase();
    let weight_bold = matches!(
        ch.font_weight(),
        Some(
            PdfFontWeight::Weight600
                | PdfFontWeight::Weight700Bold
                | PdfFontWeight::Weight800
                | PdfFontWeight::Weight900
        )
    ) || matches!(ch.font_weight(), Some(PdfFontWeight::Custom(w)) if w >= 600);
    let bold = weight_bold
        || ch.font_is_bold_reenforced()
        || ["bold", "black", "heavy", "semibold", "demi"].iter().any(|k| lower.contains(k));
    let italic = ch.font_is_italic() || lower.contains("italic") || lower.contains("oblique");
    let mono = ch.font_is_fixed_pitch()
        || ["mono", "courier", "consolas", "menlo", "inconsolata"].iter().any(|k| lower.contains(k));
    Style { bold, italic, mono }
}

fn normalize_char(c: char) -> char {
    match c {
        '\u{a0}' | '\u{2002}'..='\u{200a}' | '\t' => ' ',
        '\u{ad}' => '-',
        _ => c,
    }
}

/// Groups glyphs, in content-stream order, into line fragments.
fn build_fragments(glyphs: Vec<Glyph>) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut current: Option<Line> = None;
    let mut pending_space = false;

    for g in glyphs {
        if g.ch.is_whitespace() {
            pending_space = true;
            continue;
        }
        if let Some(line) = current.as_mut() {
            let size = line.font_size.max(g.size).max(1.0);
            let same_baseline = (g.baseline - line.baseline).abs() < 0.5 * size;
            let gap = g.bbox.x0 - line.bbox.x1;
            if same_baseline && gap > -0.5 * size && gap < 3.0 * size {
                let space = pending_space || gap > 0.2 * g.size.max(1.0);
                push_glyph(line, &g, space);
                pending_space = false;
                continue;
            }
            lines.push(current.take().unwrap());
        }
        pending_space = false;
        current = Some(Line {
            spans: vec![Span { text: g.ch.to_string(), style: g.style, font_size: g.size }],
            bbox: g.bbox,
            font_size: g.size,
            baseline: g.baseline,
            heading_hint: None,
        });
    }
    lines.extend(current);
    for line in &mut lines {
        line.font_size = dominant_size(line);
    }
    lines
}

fn push_glyph(line: &mut Line, g: &Glyph, space: bool) {
    let last = line.spans.last_mut().expect("line has a span");
    if space && !last.text.ends_with(' ') {
        last.text.push(' ');
    }
    let last = line.spans.last_mut().unwrap();
    if last.style == g.style && (last.font_size - g.size).abs() < 0.5 {
        last.text.push(g.ch);
    } else {
        line.spans.push(Span { text: g.ch.to_string(), style: g.style, font_size: g.size });
    }
    line.bbox = line.bbox.union(&g.bbox);
}

fn dominant_size(line: &Line) -> f32 {
    let mut best = (0usize, line.font_size);
    let mut counts: Vec<(f32, usize)> = Vec::new();
    for span in &line.spans {
        let n = span.text.chars().filter(|c| !c.is_whitespace()).count();
        match counts.iter_mut().find(|(s, _)| (s - span.font_size).abs() < 0.5) {
            Some((_, c)) => *c += n,
            None => counts.push((span.font_size, n)),
        }
    }
    for (size, count) in counts {
        if count > best.0 {
            best = (count, size);
        }
    }
    best.1
}

/// Joins fragments of the same visual line that the content stream emitted
/// out of order (common with per-word positioning).
fn merge_fragments(mut fragments: Vec<Line>) -> Vec<Line> {
    if fragments.len() < 2 {
        return fragments;
    }
    let mut merged: Vec<Line> = Vec::with_capacity(fragments.len());
    let mut used = vec![false; fragments.len()];
    for i in 0..fragments.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut line = std::mem::replace(&mut fragments[i], empty_line());
        loop {
            let size = line.font_size.max(1.0);
            let next = (0..fragments.len()).find(|&j| {
                !used[j] && {
                    let f = &fragments[j];
                    let gap = f.bbox.x0 - line.bbox.x1;
                    (f.baseline - line.baseline).abs() < 0.3 * size && gap > -0.5 * size && gap < 1.0 * size
                }
            });
            let Some(j) = next else { break };
            used[j] = true;
            let f = std::mem::replace(&mut fragments[j], empty_line());
            let gap = f.bbox.x0 - line.bbox.x1;
            if gap > 0.2 * size
                && let Some(last) = line.spans.last_mut()
                && !last.text.ends_with(' ')
            {
                last.text.push(' ');
            }
            line.bbox = line.bbox.union(&f.bbox);
            line.spans.extend(f.spans);
        }
        merged.push(line);
    }
    merged
}

fn empty_line() -> Line {
    Line { spans: Vec::new(), bbox: Rect::default(), font_size: 0.0, baseline: 0.0, heading_hint: None }
}

fn collect_images(document: &PdfDocument, object: &PdfPageObject, page_height: f32, out: &mut Vec<ImageItem>) {
    if let Some(form) = object.as_x_object_form_object() {
        for child in form.iter() {
            collect_images(document, &child, page_height, out);
        }
        return;
    }
    let Some(image_object) = object.as_image_object() else { return };
    let Ok(bounds) = object.bounds() else { return };
    let bbox = Rect::new(
        bounds.left().value,
        page_height - bounds.top().value,
        bounds.right().value,
        page_height - bounds.bottom().value,
    );
    // Skip decorative specks such as bullets and rules.
    if bbox.width() < 16.0 || bbox.height() < 16.0 {
        return;
    }
    let image = image_object.get_processed_image(document).or_else(|_| image_object.get_raw_image());
    if let Ok(image) = image
        && image.width() >= 16
        && image.height() >= 16
    {
        out.push(ImageItem { bbox, image });
    }
}
