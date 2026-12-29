//! Screen 03: progress, the page being read, and the log.

use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_core::LogLevel;

use crate::app::{Conversion, Workspace};
use crate::theme::Palette;
use crate::ui::{self, ButtonStyle};

const THUMB_WIDTH: f32 = 300.;

/// One line of the step list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Done,
    Active,
    Waiting,
}

/// The step list shown while converting, derived from progress.
pub fn steps(
    pages: u32,
    done: u32,
    total: u32,
    language: Option<&str>,
    found: (usize, usize),
    md_name: &str,
) -> Vec<(StepState, String)> {
    let reading_done = total > 0 && done >= total;
    let mut steps =
        vec![(StepState::Done, format!("Opened the PDF  ·  {pages} page{}", if pages == 1 { "" } else { "s" }))];
    steps.push(match language {
        Some(lang) => (StepState::Done, format!("Language  ·  {lang}")),
        None if done > 0 => (StepState::Done, "Language  ·  detected per page".to_string()),
        None => (StepState::Active, "Detecting the language".to_string()),
    });
    let (tables, formulas) = found;
    let detail = match (tables, formulas) {
        (0, 0) => String::new(),
        (t, f) => format!(
            "  ·  {t} table{} and {f} formula{} so far",
            if t == 1 { "" } else { "s" },
            if f == 1 { "" } else { "s" }
        ),
    };
    steps.push((if reading_done { StepState::Done } else { StepState::Active }, format!("Reading pages{detail}")));
    steps.push((if reading_done { StepState::Active } else { StepState::Waiting }, format!("Saving {md_name}")));
    steps
}

impl Workspace {
    pub fn render_converting(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let Conversion::Running { done, total, step, started, found, language, .. } = &self.conversion else {
            return div();
        };
        let (done, total, step, found) = (*done, *total, step.clone(), *found);
        let language = language.clone();
        let eta = (done > 0 && total > done).then(|| {
            let per_page = started.elapsed().as_secs_f32() / done as f32;
            (per_page * (total - done) as f32).ceil() as u32
        });
        let focus = self.focus_region.clone();
        let page_index = focus.as_ref().map(|f| f.page.saturating_sub(1)).unwrap_or(done.saturating_sub(1));
        let thumb = self.page_image(page_index, cx);
        let device = self.models.device_short();
        let Some(doc) = self.document.as_ref() else { return div() };
        let thumb_height = (THUMB_WIDTH * doc.aspect()).min(420.);
        let md_name = crate::app::display_name(&doc.path.with_extension("md"));
        let name = doc.name.clone();
        let pages = doc.info.page_count;
        let fraction = if total > 0 { done as f32 / total as f32 } else { 0.0 };

        let preview = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(THUMB_WIDTH))
            .child(
                div()
                    .relative()
                    .w(px(THUMB_WIDTH))
                    .h(px(thumb_height))
                    .rounded(px(6.))
                    .bg(gpui::white())
                    .when_some(thumb, |d, image| d.child(img(image).size_full().object_fit(ObjectFit::Contain)))
                    .when_some(focus.clone().filter(|f| f.bbox.x1 - f.bbox.x0 < 0.95), |d, f| {
                        let b = f.bbox;
                        let (x, y) = (THUMB_WIDTH * b.x0, thumb_height * b.y0);
                        let (w, h) = (THUMB_WIDTH * (b.x1 - b.x0), thumb_height * (b.y1 - b.y0));
                        d.child(
                            div()
                                .absolute()
                                .left(px(x))
                                .top(px(y))
                                .w(px(w))
                                .h(px(h))
                                .border_2()
                                .border_color(p.accent)
                                .bg(p.accent.opacity(0.08))
                                .rounded(px(4.)),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(x))
                                .top(px(y + h + 6.))
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(4.))
                                .bg(p.accent)
                                .text_color(p.on_accent)
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(f.label.clone()),
                        )
                    }),
            )
            .child(
                div().text_size(px(12.)).text_color(p.text_muted).child(format!("Page {} of {pages}", page_index + 1)),
            );

        let step_list = steps(pages, done, total, language.as_deref(), found, &md_name);
        let card = ui::card(p)
            .w(px(620.))
            .gap(px(22.))
            .pt(px(28.))
            .px(px(30.))
            .pb(px(26.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(format!("Converting {name}")),
                    )
                    .child(div().text_color(p.accent_text).truncate().child(step)),
            )
            .child(
                div().flex().flex_col().gap(px(10.)).child(ui::progress_bar(fraction, 8., p)).child(
                    div()
                        .flex()
                        .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(format!(
                            "{done} of {} pages  ·  {}%",
                            total.max(pages.min(1)),
                            (fraction * 100.0).round()
                        )))
                        .child(div().text_color(p.text_muted).child(match eta {
                            Some(s) => format!("About {s} s left  ·  {device}"),
                            None => device.to_string(),
                        })),
                ),
            )
            .child(div().flex().flex_col().gap(px(12.)).px(px(16.)).py(px(14.)).rounded(px(10.)).bg(p.bg).children(
                step_list.into_iter().map(|(state, text)| {
                    let (glyph, color, weight) = match state {
                        StepState::Done => ("✓", p.text_muted, FontWeight::NORMAL),
                        StepState::Active => ("●", p.accent_text, FontWeight::SEMIBOLD),
                        StepState::Waiting => ("○", p.text_subtle, FontWeight::NORMAL),
                    };
                    div()
                        .flex()
                        .gap(px(12.))
                        .text_color(color)
                        .font_weight(weight)
                        .child(div().w(px(14.)).child(glyph))
                        .child(text)
                }),
            ))
            .child(
                div().flex().justify_end().child(
                    ui::button("cancel", "Cancel", ButtonStyle::Secondary, p)
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_conversion(cx))),
                ),
            );

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div().flex().flex_1().min_h_0().items_center().justify_center().gap(px(40.)).child(preview).child(card),
            )
            .child(self.render_log(p, cx))
    }

    /// The log panel; collapses to its header when hidden.
    fn render_log(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let warnings = self.warning_count();
        let visible = self.log_visible;
        let hover = p.text;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h(px(if visible { 210. } else { 40. }))
            .px(px(24.))
            .bg(p.chrome)
            .border_t_1()
            .border_color(p.raised)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .h(px(40.))
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Log"))
                    .when(warnings > 0, |d| {
                        d.child(
                            ui::chip(
                                format!("{warnings} warning{}", if warnings == 1 { "" } else { "s" }),
                                p.warning,
                                p.warning_soft,
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("log-toggle")
                            .text_size(px(12.))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .hover(move |s| s.text_color(hover))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_log(cx)))
                            .child(if visible { "Hide log  ⌄" } else { "Show log  ⌃" }),
                    ),
            )
            .when(visible, |d| {
                d.child(
                    div()
                        .id("log-lines")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .pb(px(12.))
                        .overflow_y_scroll()
                        .font_family(ui::mono())
                        .text_size(px(11.))
                        .line_height(px(19.))
                        .children(self.log.iter().rev().take(80).collect::<Vec<_>>().into_iter().rev().map(|e| {
                            let (tag, color) = match e.level {
                                LogLevel::Info => ("INFO ", p.text_muted),
                                LogLevel::Warning => ("WARN ", p.warning),
                                LogLevel::Error => ("ERROR", p.danger),
                            };
                            div()
                                .flex()
                                .gap(px(18.))
                                .text_color(color)
                                .child(div().flex_none().child(e.time.clone()))
                                .child(div().flex_none().child(tag))
                                .child(div().min_w_0().child(e.message.clone()))
                        })),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{StepState, steps};

    #[test]
    fn steps_follow_progress() {
        let start = steps(24, 0, 0, None, (0, 0), "a.md");
        assert_eq!(start[1].0, StepState::Active);
        assert_eq!(start[3].0, StepState::Waiting);

        let mid = steps(24, 9, 24, Some("English"), (2, 1), "a.md");
        assert_eq!(mid[1], (StepState::Done, "Language  ·  English".into()));
        assert_eq!(mid[2], (StepState::Active, "Reading pages  ·  2 tables and 1 formula so far".into()));

        let end = steps(24, 24, 24, Some("English"), (0, 0), "a.md");
        assert_eq!(end[2].0, StepState::Done);
        assert_eq!(end[3], (StepState::Active, "Saving a.md".into()));
    }
}
