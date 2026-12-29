//! Building blocks shared by the screens, matching the v2 design's
//! components: Button, Segment, Field, checkbox, progress bar, chips, the
//! PDF badge and the app mark.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{MONO_FONT, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Ghost,
}

/// A text button (design component "Button").
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    style: ButtonStyle,
    p: &Palette,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(if style == ButtonStyle::Ghost { 12. } else { 16. }))
        .py(px(9.))
        .rounded(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(label.into());
    match style {
        ButtonStyle::Primary => {
            let hover = p.accent_hover;
            base.bg(p.accent).text_color(p.on_accent).hover(move |s| s.bg(hover))
        }
        ButtonStyle::Secondary => {
            let hover = p.hover;
            base.bg(p.raised).border_1().border_color(p.border_strong).text_color(p.text).hover(move |s| s.bg(hover))
        }
        ButtonStyle::Ghost => {
            let (hover, text) = (p.hover, p.text);
            base.text_color(p.text_secondary).hover(move |s| s.bg(hover).text_color(text))
        }
    }
}

/// A segmented control (design component "Segment"). `on_select` receives
/// the index of the clicked option.
pub fn segmented(
    id: impl Into<SharedString>,
    options: &[&'static str],
    selected: usize,
    enabled: bool,
    p: &Palette,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let id: SharedString = id.into();
    let on_select = Rc::new(on_select);
    div()
        .flex()
        .w_full()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(8.))
        .bg(p.bg)
        .border_1()
        .border_color(p.border)
        .when(!enabled, |d| d.opacity(0.45))
        .children(options.iter().enumerate().map(|(i, label)| {
            let is_selected = i == selected;
            let on_select = on_select.clone();
            let hover = p.hover;
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .flex_1()
                .flex()
                .justify_center()
                .py(px(7.))
                .rounded(px(6.))
                .text_size(px(12.))
                .when(is_selected, |d| d.bg(p.border).text_color(p.text).font_weight(FontWeight::SEMIBOLD))
                .when(!is_selected, |d| d.text_color(p.text_muted))
                .when(enabled && !is_selected, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                .when(enabled, |d| d.on_click(move |_, window, cx| on_select(i, window, cx)))
                .child(*label)
        }))
}

/// A form label above a control.
pub fn label(text: impl Into<SharedString>, p: &Palette) -> Div {
    div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(text.into())
}

/// Upper-case section heading (settings dialog).
pub fn section_heading(text: &'static str, p: &Palette) -> Div {
    div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text_subtle).child(text)
}

/// A static field that looks like the design's Field component, used for
/// pickers that open a menu.
pub fn field(id: impl Into<ElementId>, value: impl Into<SharedString>, chevron: bool, p: &Palette) -> Stateful<Div> {
    let hover = p.border_strong;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .px(px(12.))
        .py(px(9.))
        .rounded(px(8.))
        .bg(p.bg)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(13.))
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.border_color(hover))
        .child(div().flex_1().min_w_0().truncate().child(value.into()))
        .when(chevron, |d| d.child(div().text_color(p.text_subtle).child("⌄")))
}

/// A square checkbox.
pub fn checkbox(checked: bool, p: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded(px(4.))
        .border_1()
        .border_color(if checked { p.accent } else { p.border_strong })
        .when(checked, |d| {
            d.bg(p.accent).text_color(p.on_accent).text_size(px(11.)).font_weight(FontWeight::BOLD).child("✓")
        })
}

/// A rounded progress bar; `fraction` is clamped to 0..1.
pub fn progress_bar(fraction: f32, height: f32, p: &Palette) -> Div {
    div()
        .h(px(height))
        .w_full()
        .rounded(px(height / 2.))
        .bg(p.border)
        .overflow_hidden()
        .child(div().h_full().w(relative(fraction.clamp(0.01, 1.0))).rounded(px(height / 2.)).bg(p.accent))
}

/// A small rounded label.
pub fn chip(text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    div().flex_none().px(px(9.)).py(px(3.)).rounded(px(10.)).bg(bg).text_size(px(11.)).text_color(fg).child(text.into())
}

/// The amber "Basic quality" tag of languages read by Tesseract.
pub fn basic_chip(p: &Palette) -> Div {
    div()
        .flex_none()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(p.warning_soft)
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.warning)
        .child("Basic quality")
}

/// The note explaining "Basic quality", e.g. "Read by Tesseract: good on …".
pub fn basic_note(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(p.warning_soft.opacity(0.2))
        .border_1()
        .border_color(p.warning_soft)
        .child(div().mt(px(1.)).child(basic_chip(p)))
        .child(div().flex_1().text_size(px(12.)).text_color(p.text_secondary).child(text.into()))
}

/// The red "PDF" file badge.
pub fn pdf_badge(width: f32, height: f32, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .justify_end()
        .items_center()
        .w(px(width))
        .h(px(height))
        .pb(px(height * 0.15))
        .rounded(px(5.))
        .bg(p.danger_soft)
        .text_size(px((width * 0.27).max(7.)))
        .font_weight(FontWeight::BOLD)
        .text_color(p.danger)
        .child("PDF")
}

/// The green "M" app mark.
pub fn app_mark(size: f32, p: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(size * 0.26))
        .bg(p.brand)
        .text_color(p.on_accent)
        .text_size(px(size * 0.53))
        .font_weight(FontWeight::BOLD)
        .child("M")
}

/// A bordered card (options, progress, settings).
pub fn card(p: &Palette) -> Div {
    div().flex().flex_col().rounded(px(14.)).bg(p.card).border_1().border_color(p.border)
}

pub fn mono() -> SharedString {
    MONO_FONT.into()
}

/// "12.3 MB" / "138 MB".
pub fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 100.0 { format!("{mb:.0} MB") } else { format!("{mb:.1} MB") }
}

#[cfg(test)]
mod tests {
    use super::megabytes;

    #[test]
    fn megabyte_labels() {
        assert_eq!(megabytes(31_040_000), "31.0 MB");
        assert_eq!(megabytes(137_520_000), "138 MB");
    }
}
