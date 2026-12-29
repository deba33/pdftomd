//! Screen 04: the PDF beside its raw Markdown (read-only).

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{Conversion, GoHome, Workspace, display_name};
use crate::theme::Palette;
use crate::ui::{self, ButtonStyle};

/// What a Markdown line is, for colouring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MdKind {
    Heading,
    Table,
    Math,
    Image,
    Code,
    Text,
}

#[derive(Debug, Clone)]
pub struct MdLine {
    pub text: SharedString,
    pub kind: MdKind,
}

/// Splits Markdown into lines and tags each one, following `$$` and fenced
/// code blocks across lines.
pub fn classify(markdown: &str) -> Vec<MdLine> {
    let mut in_math = false;
    let mut in_code = false;
    markdown
        .lines()
        .map(|line| {
            let t = line.trim_start();
            let kind = if t.starts_with("```") {
                in_code = !in_code;
                MdKind::Code
            } else if in_code {
                MdKind::Code
            } else if t.starts_with("$$") {
                // `$$ x $$` on one line opens and closes; a bare `$$` toggles.
                let one_line = t.trim_end().len() > 2 && t.trim_end().ends_with("$$");
                if !one_line {
                    in_math = !in_math;
                }
                MdKind::Math
            } else if in_math {
                MdKind::Math
            } else if t.starts_with('#') {
                MdKind::Heading
            } else if t.starts_with('|') {
                MdKind::Table
            } else if t.starts_with("![") {
                MdKind::Image
            } else {
                MdKind::Text
            };
            MdLine { text: SharedString::from(line.to_string()), kind }
        })
        .collect()
}

impl Workspace {
    pub fn render_done(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let summary = self.render_summary(p, cx);
        let pdf = self.render_pdf_viewer(p, window, cx);
        let md = self.render_markdown_source(p, cx);
        div().flex().flex_col().size_full().child(summary).child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(div().flex().flex_col().flex_1().min_w_0().child(pdf))
                .child(div().w(px(1.)).h_full().bg(p.border))
                .child(div().flex().flex_col().flex_1().min_w_0().child(md)),
        )
    }

    fn render_summary(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let pages = self.document.as_ref().map(|d| d.info.page_count).unwrap_or(0);
        let (title, chips) = match &self.conversion {
            Conversion::Done { elapsed, output } => {
                let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
                let mut chips = Vec::new();
                if !output.ocr_pages.is_empty() {
                    chips.push(format!("{} read with OCR", plural(output.ocr_pages.len(), "page")));
                }
                if output.tables > 0 {
                    chips.push(plural(output.tables, "table"));
                }
                if output.formulas > 0 {
                    chips.push(plural(output.formulas, "formula"));
                }
                if output.image_count > 0 {
                    chips.push(plural(output.image_count, "image"));
                }
                (format!("Converted {pages} pages in {:.0} s", elapsed.as_secs_f32().max(1.0)), chips)
            }
            _ => ("Converted earlier".to_string(), Vec::new()),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(60.))
            .pl(px(20.))
            .pr(px(16.))
            .bg(p.card)
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(26.))
                    .rounded_full()
                    .bg(p.accent)
                    .text_color(p.on_accent)
                    .font_weight(FontWeight::BOLD)
                    .child("✓"),
            )
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .gap(px(6.))
                    .pl(px(8.))
                    .children(chips.into_iter().map(|c| ui::chip(c, p.text_secondary, p.raised))),
            )
            .child(
                ui::button("home", "⌂  Home", ButtonStyle::Secondary, p)
                    .on_click(cx.listener(|this, _, window, cx| this.go_home(&GoHome, window, cx))),
            )
            .into_any_element()
    }

    fn render_markdown_source(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let name = self.markdown_path.as_deref().map(display_name).unwrap_or_default();
        let count = self.md_lines.len();
        let gutter = px(10. + 8. * count.max(1).to_string().len() as f32);
        let open_label = self.editor.button_label();
        let colors = (p.md_heading, p.md_table, p.md_math, p.md_link, p.md_text, p.text_faint);

        let list = uniform_list(
            "md-lines",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, _cx| {
                let (heading, table, math, link, text, faint) = colors;
                range
                    .map(|i| {
                        let line = &this.md_lines[i];
                        let (color, bold) = match line.kind {
                            MdKind::Heading => (heading, true),
                            MdKind::Table => (table, false),
                            MdKind::Math => (math, false),
                            MdKind::Image => (link, false),
                            MdKind::Code => (table, false),
                            MdKind::Text => (text, false),
                        };
                        div()
                            .flex()
                            .h(px(21.))
                            .child(
                                div().flex_none().w(gutter).text_right().text_color(faint).child((i + 1).to_string()),
                            )
                            .child(
                                div()
                                    .pl(px(18.))
                                    .whitespace_nowrap()
                                    .text_color(color)
                                    .when(bold, |d| d.font_weight(FontWeight::BOLD))
                                    .child(if line.text.is_empty() {
                                        SharedString::from(" ")
                                    } else {
                                        line.text.clone()
                                    }),
                            )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.md_scroll)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .flex_1()
        .pt(px(16.))
        .pr(px(18.))
        .font_family(ui::mono())
        .text_size(px(12.));

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(p.bg)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .h(px(42.))
                    .pl(px(18.))
                    .pr(px(10.))
                    .border_b_1()
                    .border_color(p.raised)
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Markdown"))
                    .child(div().text_size(px(12.)).text_color(p.text_subtle).truncate().child(name))
                    .child(ui::chip("Read-only", p.text_muted, p.raised))
                    .child(div().flex_1())
                    .child(
                        ui::button("copy", "Copy", ButtonStyle::Ghost, p)
                            .py(px(6.))
                            .on_click(cx.listener(|this, _, _, cx| this.copy_markdown(cx))),
                    )
                    .child(
                        ui::button("reveal", "Show in folder", ButtonStyle::Ghost, p)
                            .py(px(6.))
                            .on_click(cx.listener(|this, _, _, cx| this.reveal_markdown(cx))),
                    )
                    .child(
                        ui::button("open-editor", format!("{open_label}  ↗"), ButtonStyle::Primary, p)
                            .py(px(6.))
                            .px(px(12.))
                            .on_click(cx.listener(|this, _, _, cx| this.open_in_editor(cx))),
                    ),
            )
            .child(list)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{MdKind, classify};

    #[test]
    fn lines_are_tagged() {
        let md = "# Title\n\ntext\n| a | b |\n$$\nE = mc^2\n$$\n![x](y.png)\n```\n# not a heading\n```\n$$ x $$\nafter";
        let kinds: Vec<MdKind> = classify(md).into_iter().map(|l| l.kind).collect();
        use MdKind::*;
        assert_eq!(kinds, vec![Heading, Text, Text, Table, Math, Math, Math, Image, Code, Code, Code, Math, Text]);
    }
}
