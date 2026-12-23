//! Renders laid-out blocks as CommonMark/GFM text.

use crate::extract::{Line, Style};
use crate::layout::{Block, BlockKind};

/// A block ready for output, with its image link already resolved.
pub struct PageBlocks<'a> {
    pub blocks: &'a [Block],
    /// Link target for each image on the page, by image index.
    pub image_links: &'a [Option<String>],
    pub page_number: u32,
}

enum Out {
    Heading(u8, String),
    Paragraph(String),
    ListItem(String),
    Code(String),
    Image(String),
    /// Pre-rendered Markdown (tables).
    Raw(String),
    Formula(String),
}

pub fn render_document(pages: &[PageBlocks]) -> String {
    let mut out: Vec<Out> = Vec::new();
    for page in pages {
        for block in page.blocks {
            let rendered = match &block.kind {
                BlockKind::Heading(level) => Out::Heading(*level, render_inline(&block.lines, true)),
                BlockKind::Paragraph => Out::Paragraph(escape_block_start(&render_inline(&block.lines, false))),
                BlockKind::ListItem => Out::ListItem(render_list_item(&block.lines)),
                BlockKind::Code => Out::Code(render_code(&block.lines)),
                BlockKind::Table(md) => Out::Raw(md.clone()),
                BlockKind::Formula(tex) => Out::Formula(tex.clone()),
                BlockKind::Image(i) => match page.image_links.get(*i).and_then(Option::as_ref) {
                    Some(link) => Out::Image(format!("![Image from page {}]({})", page.page_number, link_target(link))),
                    None => continue,
                },
            };
            // Re-join a paragraph split by a column or page break.
            if let (Some(Out::Paragraph(prev)), Out::Paragraph(next)) = (out.last_mut(), &rendered)
                && !ends_sentence(prev)
                && next.chars().next().is_some_and(char::is_lowercase)
            {
                join_text(prev, next);
                continue;
            }
            if !matches!(&rendered, Out::Heading(_, t) | Out::Paragraph(t) if t.trim().is_empty()) {
                out.push(rendered);
            }
        }
    }

    let mut md = String::new();
    for (i, block) in out.iter().enumerate() {
        if i > 0 {
            let tight = matches!((&out[i - 1], block), (Out::ListItem(_), Out::ListItem(_)));
            md.push_str(if tight { "\n" } else { "\n\n" });
        }
        match block {
            Out::Heading(level, text) => {
                md.push_str(&"#".repeat(*level as usize));
                md.push(' ');
                md.push_str(text.trim());
            }
            Out::Paragraph(text) | Out::ListItem(text) | Out::Image(text) => md.push_str(text.trim_end()),
            Out::Code(text) => {
                md.push_str("```\n");
                md.push_str(text);
                md.push_str("\n```");
            }
            Out::Raw(text) => md.push_str(text.trim_end()),
            Out::Formula(tex) => {
                md.push_str("$$\n");
                md.push_str(tex.trim());
                md.push_str("\n$$");
            }
        }
    }
    if !md.is_empty() {
        md.push('\n');
    }
    md
}

fn ends_sentence(text: &str) -> bool {
    matches!(text.trim_end().chars().last(), Some('.' | '!' | '?' | ':' | ';' | '"' | '”' | ')' | '*'))
}

/// Joins two pieces of running text, removing a line-end hyphen when the word continues.
fn join_text(prev: &mut String, next: &str) {
    let trimmed_len = prev.trim_end().len();
    prev.truncate(trimmed_len);
    let next = next.trim_start();
    let hyphenated = prev.ends_with('-')
        && prev[..prev.len() - 1].chars().last().is_some_and(char::is_alphabetic)
        && next.chars().next().is_some_and(char::is_lowercase);
    if hyphenated {
        prev.pop();
    } else if !prev.is_empty() {
        prev.push(' ');
    }
    prev.push_str(next);
}

fn link_target(link: &str) -> String {
    let link = link.replace('\\', "/");
    if link.contains([' ', '(', ')']) { format!("<{link}>") } else { link }
}

/// Collects styled runs over several lines, joining lines with spaces.
fn runs(lines: &[Line], drop_bold: bool) -> Vec<(String, Style)> {
    let mut runs: Vec<(String, Style)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0
            && let Some((last, _)) = runs.last_mut()
        {
            let next = line.text();
            let keep = last.trim_end().len();
            last.truncate(keep);
            let hyphenated = last.ends_with('-')
                && last[..last.len() - 1].chars().last().is_some_and(char::is_alphabetic)
                && next.trim_start().chars().next().is_some_and(char::is_lowercase);
            if hyphenated {
                last.pop();
            } else {
                last.push(' ');
            }
        }
        for (j, span) in line.spans.iter().enumerate() {
            let mut style = span.style;
            if drop_bold {
                style.bold = false;
            }
            let text = if i > 0 && j == 0 { span.text.trim_start() } else { span.text.as_str() };
            match runs.last_mut() {
                Some((existing, s)) if *s == style => existing.push_str(text),
                _ => runs.push((text.to_string(), style)),
            }
        }
    }
    runs
}

fn render_inline(lines: &[Line], drop_bold: bool) -> String {
    render_runs(&runs(lines, drop_bold))
}

fn render_runs(runs: &[(String, Style)]) -> String {
    let mut out = String::new();
    for (text, style) in runs {
        let core = text.trim();
        if core.is_empty() {
            out.push_str(text);
            continue;
        }
        let lead = &text[..text.len() - text.trim_start().len()];
        let trail = &text[text.trim_end().len()..];
        out.push_str(lead);
        if style.mono {
            let fence = if core.contains('`') { "``" } else { "`" };
            out.push_str(fence);
            out.push_str(core);
            out.push_str(fence);
        } else {
            let marker = match (style.bold, style.italic) {
                (true, true) => "***",
                (true, false) => "**",
                (false, true) => "*",
                (false, false) => "",
            };
            out.push_str(marker);
            out.push_str(&escape_inline(core));
            out.push_str(marker);
        }
        out.push_str(trail);
    }
    out
}

/// Escapes characters that Markdown would otherwise interpret.
fn escape_inline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        let escape = match c {
            '\\' | '*' | '`' => true,
            '_' => !(prev.is_some_and(char::is_alphanumeric) && next.is_some_and(char::is_alphanumeric)),
            '<' => next.is_some_and(|n| n.is_ascii_alphabetic() || n == '/' || n == '!'),
            '~' => next == Some('~') || prev == Some('~'),
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Escapes a paragraph start that would read as a heading, quote or list.
fn escape_block_start(text: &str) -> String {
    let trimmed = text.trim_start();
    let needs = trimmed.starts_with('#')
        || trimmed.starts_with('>')
        || trimmed.starts_with("- ")
        || trimmed.starts_with("+ ")
        || trimmed.starts_with('|')
        || {
            let digits: String = trimmed.chars().take_while(char::is_ascii_digit).collect();
            !digits.is_empty()
                && digits.len() <= 9
                && trimmed[digits.len()..].starts_with(['.', ')'])
                && trimmed[digits.len() + 1..].starts_with(' ')
        };
    if !needs {
        return trimmed.to_string();
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 { format!("{}\\{}", &trimmed[..digits], &trimmed[digits..]) } else { format!("\\{trimmed}") }
}

fn render_list_item(lines: &[Line]) -> String {
    let mut item_runs = runs(lines, false);
    // Strip the marker from the start of the first run(s).
    let full: String = item_runs.iter().map(|(t, _)| t.as_str()).collect();
    let trimmed = full.trim_start();
    let marker = trimmed.split_whitespace().next().unwrap_or("").to_string();
    let mut to_remove = full.len() - trimmed.len() + marker.len();
    for (text, _) in item_runs.iter_mut() {
        if to_remove == 0 {
            break;
        }
        let n = to_remove.min(text.len());
        text.replace_range(..n, "");
        to_remove -= n;
    }
    let body = render_runs(&item_runs);
    let body = body.trim();

    let core = marker.trim_start_matches('(');
    let number = core.trim_end_matches(['.', ')']);
    if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) && !marker.starts_with('(') {
        format!("{number}. {body}")
    } else if number.chars().count() == core.chars().count() {
        // A bullet glyph.
        format!("- {body}")
    } else {
        format!("- {} {body}", escape_inline(&marker))
    }
}

fn render_code(lines: &[Line]) -> String {
    let left = lines.iter().map(|l| l.bbox.x0).fold(f32::INFINITY, f32::min);
    lines
        .iter()
        .map(|line| {
            let char_width = (line.font_size * 0.6).max(1.0);
            let indent = ((line.bbox.x0 - left) / char_width).round().max(0.0) as usize;
            format!("{}{}", " ".repeat(indent), line.text().trim_end())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_hyphenated_words() {
        let mut s = "a well-known docu-".to_string();
        join_text(&mut s, "ment here");
        assert_eq!(s, "a well-known document here");

        let mut s = "pre-".to_string();
        join_text(&mut s, "Raphaelite");
        assert_eq!(s, "pre- Raphaelite");
    }

    #[test]
    fn escapes_markdown_syntax() {
        assert_eq!(escape_inline("2 * 3 = 6"), "2 \\* 3 = 6");
        assert_eq!(escape_inline("snake_case"), "snake_case");
        assert_eq!(escape_inline("_lead"), "\\_lead");
        assert_eq!(escape_inline("a < b and <div>"), "a < b and \\<div>");
        assert_eq!(escape_block_start("# not a heading"), "\\# not a heading");
        assert_eq!(escape_block_start("2024. A year"), "2024\\. A year");
    }

    #[test]
    fn wraps_link_targets_with_spaces() {
        assert_eq!(link_target("my file_images\\a.png"), "<my file_images/a.png>");
        assert_eq!(link_target("doc_images/a.png"), "doc_images/a.png");
    }
}
