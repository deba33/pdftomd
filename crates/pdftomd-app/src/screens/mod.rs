//! The window: title bar, the current screen, and the Settings overlay.

pub mod converting;
pub mod done;
pub mod home;
pub mod options;
pub mod pdf_view;
pub mod settings;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{Screen, Workspace};
use crate::theme::{Palette, UI_FONT, palette};

const CHROME_FONT: &str = "Segoe MDL2 Assets";

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx).clone();
        let body = match self.screen {
            Screen::Home => self.render_home(&p, cx).into_any_element(),
            Screen::Options => self.render_options(&p, cx).into_any_element(),
            Screen::Converting => self.render_converting(&p, cx).into_any_element(),
            Screen::Done => self.render_done(&p, window, cx).into_any_element(),
        };

        div()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::open_file))
            .on_action(cx.listener(Self::convert))
            .on_action(cx.listener(Self::go_home))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(path) = paths.paths().first() {
                    this.load_document(path.clone(), window, cx);
                }
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .font_family(UI_FONT)
            .text_size(px(13.))
            .text_color(p.text)
            .child(self.render_title_bar(&p, cx))
            .child(div().flex().flex_col().flex_1().min_h_0().child(body))
            .when(self.models.settings_open, |d| d.child(self.render_settings(&p, cx)))
    }
}

impl Workspace {
    /// Design component "TitleBar": mark, app name, context, settings, window controls.
    fn render_title_bar(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let context: SharedString = match (&self.screen, &self.document) {
            (Screen::Home, _) | (_, None) => "Home".into(),
            (_, Some(doc)) => doc.name.clone(),
        };
        let control = |id: &'static str, glyph: &'static str, area: WindowControlArea, close: bool| {
            let hover_bg: Hsla = if close { rgb(0xC42B1C).into() } else { p.hover };
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .w(px(46.))
                .h_full()
                .font_family(CHROME_FONT)
                .text_size(px(10.))
                .text_color(p.text_muted)
                .window_control_area(area)
                .hover(move |s| if close { s.bg(hover_bg).text_color(gpui::white()) } else { s.bg(hover_bg) })
                .child(glyph)
        };
        let hover = p.hover;

        div()
            .id("title-bar")
            .flex()
            .flex_none()
            .items_center()
            .h(px(44.))
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.raised)
            // Only this part drags the window, so the buttons keep their clicks.
            .child(
                div()
                    .id("title-drag")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .pl(px(16.))
                    .gap(px(10.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(crate::ui::app_mark(22., p))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("PDF2MD"))
                    .child(div().text_color(p.border_strong).child("/"))
                    .child(div().text_color(p.text_muted).truncate().child(context)),
            )
            .child(
                div()
                    .id("settings-button")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(34.))
                    .h(px(30.))
                    .rounded(px(7.))
                    .font_family(CHROME_FONT)
                    .text_size(px(15.))
                    .text_color(p.text_secondary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx)))
                    .child("\u{E713}"),
            )
            .child(
                div()
                    .flex()
                    .h_full()
                    .ml(px(8.))
                    .child(control("win-min", "\u{E921}", WindowControlArea::Min, false))
                    .child(control("win-max", "\u{E922}", WindowControlArea::Max, false))
                    .child(control("win-close", "\u{E8BB}", WindowControlArea::Close, true)),
            )
            .into_any_element()
    }
}
