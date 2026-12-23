//! Small building blocks shared by the views: buttons, segmented controls and
//! section headings, styled after the design's components.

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

/// A text button. `full_width` stretches it to its container.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    style: ButtonStyle,
    palette: &Palette,
) -> Stateful<Div> {
    let p = palette;
    let base = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(if style == ButtonStyle::Ghost { 10. } else { 14. }))
        .py(px(7.))
        .rounded(px(6.))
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
            base.bg(p.surface).border_1().border_color(p.border_strong).text_color(p.text).hover(move |s| s.bg(hover))
        }
        ButtonStyle::Ghost => {
            let hover = p.hover;
            base.text_color(p.text_secondary).hover(move |s| s.bg(hover))
        }
    }
}

/// Makes a button look and act disabled.
pub fn disabled(button: Stateful<Div>, is_disabled: bool) -> Stateful<Div> {
    if is_disabled { button.opacity(0.4).cursor_default() } else { button }
}

/// A segmented control. `on_select` receives the index of the clicked option.
pub fn segmented(
    id: impl Into<SharedString>,
    options: &[&'static str],
    selected: usize,
    enabled: bool,
    palette: &Palette,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let id: SharedString = id.into();
    let on_select = Rc::new(on_select);
    let p = palette;
    div()
        .flex()
        .w_full()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(7.))
        .bg(p.track)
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
                .py(px(5.))
                .rounded(px(5.))
                .text_size(px(12.))
                .when(is_selected, |d| {
                    d.bg(p.segment_selected).text_color(p.text).font_weight(FontWeight::SEMIBOLD).shadow(vec![
                        BoxShadow {
                            color: hsla(0., 0., 0., 0.12),
                            offset: point(px(0.), px(1.)),
                            blur_radius: px(2.),
                            spread_radius: px(0.),
                            inset: false,
                        },
                    ])
                })
                .when(!is_selected, |d| d.text_color(p.text_muted))
                .when(enabled && !is_selected, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                .when(enabled, |d| d.on_click(move |_, window, cx| on_select(i, window, cx)))
                .child(*label)
        }))
}

/// Upper-case section heading used in the sidebar.
pub fn section_heading(text: &'static str, palette: &Palette) -> Div {
    div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(palette.text_subtle).child(text)
}

/// Small helper text under a control.
pub fn help_text(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div().text_size(px(11.)).line_height(px(16.)).text_color(palette.text_subtle).child(text.into())
}

/// The red "PDF" file badge.
pub fn pdf_badge(width: f32, height: f32, muted: bool, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .justify_end()
        .items_center()
        .w(px(width))
        .h(px(height))
        .pb(px(height * 0.15))
        .rounded(px(4.))
        .bg(if muted { palette.placeholder } else { palette.danger_soft })
        .text_size(px((width * 0.28).max(7.)))
        .font_weight(FontWeight::BOLD)
        .text_color(if muted { palette.text_subtle } else { palette.danger })
        .child("PDF")
}

/// The green "M" app mark.
pub fn app_mark(size: f32, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(size * 0.25))
        .bg(palette.accent)
        .text_color(palette.on_accent)
        .text_size(px(size * 0.55))
        .font_weight(FontWeight::BOLD)
        .child("M")
}

pub fn mono() -> SharedString {
    MONO_FONT.into()
}
