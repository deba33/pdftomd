//! Puts page content into reading order and groups it into Markdown blocks.

use std::collections::HashMap;

use crate::extract::{Line, PageContent, SpecialKind};
use crate::geometry::Rect;
use crate::model::ReadingOrder;

#[derive(Debug, Clone, PartialEq)]
pub enum BlockKind {
    Heading(u8),
    Paragraph,
    ListItem,
    Code,
    /// Index into [`PageContent::images`].
    Image(usize),
    /// A table, already in Markdown.
    Table(String),
    /// A display formula in LaTeX.
    Formula(String),
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: BlockKind,
    pub lines: Vec<Line>,
    pub bbox: Rect,
}

/// Font statistics gathered over the whole document.
#[derive(Debug, Clone)]
pub struct DocStats {
    pub body_size: f32,
    /// Font sizes used for headings, largest first. Index + 1 is the heading level.
    pub heading_sizes: Vec<f32>,
}

fn round_size(size: f32) -> f32 {
    (size * 2.0).round() / 2.0
}

pub fn document_stats(pages: &[PageContent]) -> DocStats {
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for line in pages.iter().flat_map(|p| &p.lines) {
        *counts.entry((round_size(line.font_size) * 2.0) as u32).or_default() += line.char_count();
    }
    let body_size = counts.iter().max_by_key(|(_, count)| **count).map(|(size, _)| *size as f32 / 2.0).unwrap_or(10.0);

    let mut heading_sizes: Vec<f32> =
        counts.keys().map(|s| *s as f32 / 2.0).filter(|s| *s > body_size * 1.15).collect();
    heading_sizes.sort_by(|a, b| b.total_cmp(a));
    heading_sizes.truncate(4);
    DocStats { body_size, heading_sizes }
}

/// Removes running headers, footers and page numbers repeated across pages.
pub fn remove_running_headers(pages: &mut [PageContent]) {
    if pages.len() < 2 {
        return;
    }
    let key = |page: &PageContent, line: &Line| -> Option<String> {
        let band = page.height * 0.08;
        let in_margin = line.bbox.y1 < band || line.bbox.y0 > page.height - band;
        in_margin.then(|| {
            line.text().trim().to_lowercase().chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect()
        })
    };

    let mut counts: HashMap<String, usize> = HashMap::new();
    for page in pages.iter() {
        let mut seen: Vec<String> = page.lines.iter().filter_map(|l| key(page, l)).collect();
        seen.sort();
        seen.dedup();
        for k in seen {
            *counts.entry(k).or_default() += 1;
        }
    }
    let threshold = (pages.len() / 2).max(2);
    for page in pages.iter_mut() {
        let keep: Vec<bool> = page
            .lines
            .iter()
            .map(|line| match key(page, line) {
                Some(k) => !(counts.get(&k).copied().unwrap_or(0) >= threshold || is_page_number(&k)),
                None => true,
            })
            .collect();
        let mut keep = keep.into_iter();
        page.lines.retain(|_| keep.next().unwrap());
    }
}

fn is_page_number(normalized: &str) -> bool {
    let s = normalized.trim_start_matches("page").trim();
    !s.is_empty()
        && s.chars().all(|c| c == '#' || c == ' ' || c == '/' || c == '-' || c == 'o' || c == 'f')
        && s.contains('#')
}

#[derive(Clone, Copy)]
enum Item {
    Line(usize),
    Image(usize),
    Special(usize),
}

pub fn layout_page(page: &PageContent, stats: &DocStats, order: ReadingOrder) -> Vec<Block> {
    let mut items: Vec<(Item, Rect)> = page.lines.iter().enumerate().map(|(i, l)| (Item::Line(i), l.bbox)).collect();
    items.extend(page.images.iter().enumerate().map(|(i, img)| (Item::Image(i), img.bbox)));
    items.extend(page.special.iter().enumerate().map(|(i, s)| (Item::Special(i), s.bbox)));

    let ordered: Vec<usize> = match order {
        ReadingOrder::Auto => {
            let boxes: Vec<Rect> = items.iter().map(|(_, b)| *b).collect();
            let mut out = Vec::with_capacity(items.len());
            let min_col_gap = (stats.body_size * 1.2).max(8.0);
            xy_cut((0..items.len()).collect(), &boxes, min_col_gap, &mut out);
            out
        }
        ReadingOrder::PdfOrder => stream_order(page, &items),
    };

    build_blocks(page, stats, ordered.into_iter().map(|i| items[i].0).collect())
}

/// Text lines in content-stream order, with each image, table or formula
/// placed before the first line that starts below its top edge.
fn stream_order(page: &PageContent, items: &[(Item, Rect)]) -> Vec<usize> {
    let line_count = page.lines.len();
    let mut out: Vec<usize> = (0..line_count).collect();
    for (other, (_, bbox)) in items.iter().enumerate().skip(line_count) {
        let top = bbox.y0;
        let pos = out.iter().position(|&i| i < line_count && items[i].1.y0 > top).unwrap_or(out.len());
        out.insert(pos, other);
    }
    out
}

/// Largest whitespace gap along one axis: `(gap size, cut coordinate)`.
fn largest_gap(items: &[usize], boxes: &[Rect], vertical_cut: bool) -> Option<(f32, f32)> {
    let mut spans: Vec<(f32, f32)> = items
        .iter()
        .map(|&i| {
            let b = boxes[i];
            if vertical_cut { (b.x0, b.x1) } else { (b.y0, b.y1) }
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(f32, f32)> = None;
    let mut reach = spans[0].1;
    for &(start, end) in &spans[1..] {
        let gap = start - reach;
        if gap > 0.0 && best.is_none_or(|(g, _)| gap > g) {
            best = Some((gap, reach + gap / 2.0));
        }
        reach = reach.max(end);
    }
    best
}

/// Recursive XY-cut: split by the widest whitespace gap, preferring column
/// gutters, until no gap remains; then read rows top to bottom.
fn xy_cut(items: Vec<usize>, boxes: &[Rect], min_col_gap: f32, out: &mut Vec<usize>) {
    if items.len() <= 1 {
        out.extend(items);
        return;
    }
    let vertical = largest_gap(&items, boxes, true).filter(|(g, _)| *g >= min_col_gap);
    let horizontal = largest_gap(&items, boxes, false).filter(|(g, _)| *g > 0.5);

    let split = match (vertical, horizontal) {
        (Some(v), Some(h)) if v.0 >= h.0 => Some((true, v.1)),
        (Some(v), None) => Some((true, v.1)),
        (_, Some(h)) => Some((false, h.1)),
        (None, None) => None,
    };

    match split {
        Some((is_vertical, cut)) => {
            let (first, second): (Vec<usize>, Vec<usize>) = items.into_iter().partition(|&i| {
                let b = boxes[i];
                if is_vertical { b.x1 <= cut } else { b.y1 <= cut }
            });
            xy_cut(first, boxes, min_col_gap, out);
            xy_cut(second, boxes, min_col_gap, out);
        }
        None => out.extend(sort_rows(items, boxes)),
    }
}

/// Orders items top to bottom, and left to right within a row.
fn sort_rows(mut items: Vec<usize>, boxes: &[Rect]) -> Vec<usize> {
    items.sort_by(|&a, &b| boxes[a].y0.total_cmp(&boxes[b].y0));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for i in items {
        match rows.last_mut() {
            Some(row) if same_row(&boxes[row[0]], &boxes[i]) => row.push(i),
            _ => rows.push(vec![i]),
        }
    }
    rows.into_iter()
        .flat_map(|mut row| {
            row.sort_by(|&a, &b| boxes[a].x0.total_cmp(&boxes[b].x0));
            row
        })
        .collect()
}

fn same_row(a: &Rect, b: &Rect) -> bool {
    a.vertical_overlap(b) > 0.5 * a.height().min(b.height())
}

fn list_marker_len(text: &str) -> Option<usize> {
    let trimmed = text.trim_start();
    let first = trimmed.split_whitespace().next()?;
    if trimmed.len() == first.len() {
        return None; // marker with no text after it
    }
    const BULLETS: &[&str] =
        &["•", "◦", "▪", "▫", "●", "○", "■", "□", "–", "—", "-", "*", "‣", "⁃", "·", "➢", "✓", "✔"];
    if BULLETS.contains(&first) {
        return Some(first.len());
    }
    let core = first.trim_start_matches('(');
    let body = core.strip_suffix('.').or_else(|| core.strip_suffix(')'))?;
    let numeric = !body.is_empty() && body.len() <= 3 && body.chars().all(|c| c.is_ascii_digit());
    let roman = !body.is_empty() && body.len() <= 4 && body.chars().all(|c| "ivxIVX".contains(c));
    let letter = body.len() == 1 && body.chars().all(|c| c.is_ascii_lowercase());
    (numeric || roman || letter).then_some(first.len())
}

pub fn is_list_item_start(line: &Line) -> bool {
    list_marker_len(&line.text()).is_some()
}

fn heading_level(line: &Line, stats: &DocStats) -> Option<u8> {
    if line.heading_hint.is_some() {
        return line.heading_hint;
    }
    let size = round_size(line.font_size);
    stats.heading_sizes.iter().position(|s| (s - size).abs() < 0.26).map(|i| i as u8 + 1)
}

fn ends_sentence(text: &str) -> bool {
    matches!(text.trim_end().chars().last(), Some('.' | '!' | '?' | ':' | '"' | '”'))
}

fn build_blocks(page: &PageContent, stats: &DocStats, order: Vec<Item>) -> Vec<Block> {
    // Typical spacing between consecutive lines of running text on this page.
    let mut gaps: Vec<f32> = Vec::new();
    let mut prev: Option<&Line> = None;
    for item in &order {
        if let Item::Line(i) = item {
            let line = &page.lines[*i];
            if let Some(p) = prev {
                let gap = line.bbox.y0 - p.bbox.y1;
                if gap >= -1.0 && (p.font_size - line.font_size).abs() < 0.5 && gap < 2.0 * line.font_size {
                    gaps.push(gap);
                }
            }
            prev = Some(line);
        } else {
            prev = None;
        }
    }
    gaps.sort_by(f32::total_cmp);
    let typical_gap = gaps.get(gaps.len() / 2).copied().unwrap_or(2.0).max(0.0);

    let mut blocks: Vec<Block> = Vec::new();
    for item in order {
        let line_index = match item {
            Item::Image(i) => {
                blocks.push(Block { kind: BlockKind::Image(i), lines: Vec::new(), bbox: page.images[i].bbox });
                continue;
            }
            Item::Special(i) => {
                let special = &page.special[i];
                let kind = match &special.kind {
                    SpecialKind::Table(md) => BlockKind::Table(md.clone()),
                    SpecialKind::Formula(tex) => BlockKind::Formula(tex.clone()),
                };
                blocks.push(Block { kind, lines: Vec::new(), bbox: special.bbox });
                continue;
            }
            Item::Line(i) => i,
        };
        let line = page.lines[line_index].clone();
        let text = line.text();
        let level = heading_level(&line, stats).filter(|_| text.chars().count() < 200);
        let kind = if let Some(level) = level {
            BlockKind::Heading(level)
        } else if line.is_mono() {
            BlockKind::Code
        } else if is_list_item_start(&line) {
            BlockKind::ListItem
        } else {
            BlockKind::Paragraph
        };

        if let Some(block) = blocks.last_mut()
            && continues_block(block, &line, &kind, typical_gap)
        {
            block.bbox = block.bbox.union(&line.bbox);
            block.lines.push(line);
            continue;
        }
        blocks.push(Block { kind, bbox: line.bbox, lines: vec![line] });
    }

    promote_bold_headings(&mut blocks, stats);
    blocks
}

fn continues_block(block: &Block, line: &Line, kind: &BlockKind, typical_gap: f32) -> bool {
    let Some(prev) = block.lines.last() else { return false };
    let size = line.font_size.max(1.0);

    // Pieces of the same visual row (split by a wide gap) always stay together.
    if same_row(&prev.bbox, &line.bbox) && line.bbox.x0 >= prev.bbox.x1 - 1.0 {
        return !matches!(block.kind, BlockKind::Image(_));
    }

    let gap = line.bbox.y0 - prev.bbox.y1;
    if gap < -0.5 * size || gap > typical_gap + 0.45 * size {
        return false;
    }
    if (prev.font_size - line.font_size).abs() >= 0.5 {
        return false;
    }

    match (&block.kind, kind) {
        (BlockKind::Heading(a), BlockKind::Heading(b)) => a == b && block.lines.len() < 3,
        (BlockKind::Code, BlockKind::Code) => true,
        (BlockKind::ListItem, BlockKind::Paragraph) => line.bbox.x0 > block.bbox.x0 + 0.5 * size,
        (BlockKind::Paragraph, BlockKind::Paragraph) => {
            let prev_text = prev.text();
            let short_prev = prev.bbox.x1 < block.bbox.x1 - 0.25 * block.bbox.width();
            let indented = line.bbox.x0 > block.bbox.x0 + 1.0 * size;
            !(ends_sentence(&prev_text) && (short_prev || indented))
        }
        _ => false,
    }
}

/// A short, bold, body-sized line standing alone is treated as a heading.
fn promote_bold_headings(blocks: &mut [Block], stats: &DocStats) {
    let level = (stats.heading_sizes.len() as u8 + 1).min(6);
    for i in 0..blocks.len() {
        let block = &blocks[i];
        if block.kind != BlockKind::Paragraph || block.lines.len() != 1 {
            continue;
        }
        let line = &block.lines[0];
        let text = line.text();
        let text = text.trim();
        let followed_by_text =
            matches!(blocks.get(i + 1).map(|b| &b.kind), Some(BlockKind::Paragraph | BlockKind::ListItem));
        if line.is_bold()
            && followed_by_text
            && (2..80).contains(&text.chars().count())
            && !text.ends_with(['.', ',', ';'])
        {
            blocks[i].kind = BlockKind::Heading(level);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_markers() {
        assert_eq!(list_marker_len("• item"), Some("•".len()));
        assert_eq!(list_marker_len("12. Twelfth"), Some(3));
        assert_eq!(list_marker_len("(iv) roman"), Some(4));
        assert_eq!(list_marker_len("a) letter"), Some(2));
        assert_eq!(list_marker_len("2024. A year"), None);
        assert_eq!(list_marker_len("Plain text"), None);
        assert_eq!(list_marker_len("•"), None);
    }

    #[test]
    fn page_numbers() {
        assert!(is_page_number("#"));
        assert!(is_page_number("page ## of ##"));
        assert!(is_page_number("# / ##"));
        assert!(!is_page_number("chapter #"));
    }

    #[test]
    fn xy_cut_reads_columns_before_rows() {
        // Title across the top, then two columns of three lines each.
        let mut boxes = vec![Rect::new(50.0, 40.0, 550.0, 60.0)];
        for row in 0..3 {
            let y = 100.0 + row as f32 * 14.0;
            boxes.push(Rect::new(50.0, y, 280.0, y + 11.0));
        }
        for row in 0..3 {
            let y = 100.0 + row as f32 * 14.0;
            boxes.push(Rect::new(320.0, y, 550.0, y + 11.0));
        }
        let mut out = Vec::new();
        xy_cut((0..boxes.len()).collect(), &boxes, 12.0, &mut out);
        assert_eq!(out, vec![0, 1, 2, 3, 4, 5, 6]);
    }
}
