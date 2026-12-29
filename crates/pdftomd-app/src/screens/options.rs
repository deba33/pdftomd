//! Screen 02: options for the picked PDF.

use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_core::{OcrMode, ReadingOrder};
use pdftomd_ocr::Language;

use crate::app::{Convert, GoHome, Menu, OpenFile, Workspace};
use crate::theme::Palette;
use crate::ui::{self, ButtonStyle};

const THUMB_WIDTH: f32 = 320.;

impl Workspace {
    pub fn render_options(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let thumb = self.page_image(0, cx);
        let Some(doc) = self.document.as_ref() else { return div() };
        let thumb_height = (THUMB_WIDTH * doc.aspect()).min(450.);
        let meta = format!(
            "{} page{} · {} · {}",
            doc.info.page_count,
            if doc.info.page_count == 1 { "" } else { "s" },
            pdftomd_core::validation::format_file_size(doc.size),
            doc.folder()
        );
        let name = doc.name.clone();
        let this = cx.entity();
        let language = self.language_picker(p, cx);

        let ocr_index = match self.options.ocr_mode {
            OcrMode::Auto => 0,
            OcrMode::Always => 1,
            OcrMode::Off => 2,
        };
        let order_index = match self.options.reading_order {
            ReadingOrder::Auto => 0,
            ReadingOrder::PdfOrder => 1,
        };

        let file_panel = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .w(px(THUMB_WIDTH))
            .child(
                div()
                    .w(px(THUMB_WIDTH))
                    .h(px(thumb_height))
                    .rounded(px(6.))
                    .bg(gpui::white())
                    .overflow_hidden()
                    .shadow(vec![BoxShadow {
                        color: hsla(0., 0., 0., 0.5),
                        offset: point(px(0.), px(12.)),
                        blur_radius: px(32.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                    .when_some(thumb, |d, image| d.child(img(image).size_full().object_fit(ObjectFit::Contain))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().child(name))
                    .child(div().text_size(px(12.)).text_color(p.text_muted).truncate().child(meta)),
            )
            .child(
                ui::button("choose-another", "Choose another PDF", ButtonStyle::Secondary, p)
                    .w_full()
                    .on_click(cx.listener(|this, _, window, cx| this.open_file(&OpenFile, window, cx))),
            );

        let option = |title: &'static str, control: AnyElement| {
            div().flex().flex_col().gap(px(8.)).child(ui::label(title, p)).child(control)
        };

        let card = ui::card(p)
            .w(px(620.))
            .gap(px(22.))
            .pt(px(28.))
            .px(px(30.))
            .pb(px(26.))
            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("Conversion options"))
            .when_some(self.error.clone(), |d, e| {
                d.child(div().px(px(12.)).py(px(9.)).rounded(px(8.)).bg(p.danger_soft).text_color(p.danger).child(e))
            })
            .child(option(
                "OCR",
                ui::segmented("ocr", &["Auto", "Always", "Off"], ocr_index, true, p, {
                    let this = this.clone();
                    move |i, _, cx| this.update(cx, |this, cx| this.set_ocr_mode(i, cx))
                })
                .into_any_element(),
            ))
            .child(option(
                "Reading order",
                ui::segmented("order", &["Detect columns", "PDF order"], order_index, true, p, {
                    let this = this.clone();
                    move |i, _, cx| this.update(cx, |this, cx| this.set_reading_order(i, cx))
                })
                .into_any_element(),
            ))
            .child(option("Language", language))
            .when_some(self.language.filter(|l| l.is_basic()), |d, lang| {
                d.child(ui::basic_note(
                    format!("{} is read by Tesseract: {}", lang.name(), crate::models::BASIC_QUALITY),
                    p,
                ))
            })
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(div().flex_1().child(option("Pages", Input::new(&self.page_range).into_any_element())))
                    .child(div().flex_1().child(option("Password", Input::new(&self.password).into_any_element()))),
            )
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        ui::button("home", "← Home", ButtonStyle::Ghost, p)
                            .on_click(cx.listener(|this, _, window, cx| this.go_home(&GoHome, window, cx))),
                    )
                    .child(
                        ui::button("convert", "Convert to Markdown", ButtonStyle::Primary, p)
                            .px(px(24.))
                            .py(px(12.))
                            .on_click(cx.listener(|this, _, window, cx| this.convert(&Convert, window, cx))),
                    ),
            );

        div().flex().flex_1().items_center().justify_center().gap(px(40.)).child(file_panel).child(card)
    }

    /// The Language field and, when open, its menu.
    fn language_picker(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let value = match self.language {
            None => "Auto-detect".to_string(),
            Some(lang) => lang.name().to_string(),
        };
        let open = self.menu == Some(Menu::Language);

        let selected = self.language;
        let item = |id: usize, name: &'static str, native: &'static str, choice: Option<Language>| {
            let hover = p.hover;
            let active = choice == selected;
            div()
                .id(("language-item", id))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(7.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .when(active, |d| d.bg(p.accent_soft))
                .on_click(cx.listener(move |this, _, _, cx| this.set_language(choice, cx)))
                .child(div().child(name))
                .child(div().flex_1().text_size(px(12.)).text_color(p.text_subtle).truncate().child(native))
                .when(active, |d| d.child(div().text_color(p.accent_text).child("✓")))
        };

        let query = self.language_filter.read(cx).value().to_string();
        let mut items = Vec::new();
        if query.trim().is_empty() {
            items.push(item(0, "Auto-detect", "", None));
        }
        let languages = crate::models::search_languages(&query, |l| self.models.reads(l), true);
        for (i, lang) in languages.iter().copied().enumerate() {
            items.push(item(i + 1, lang.name(), lang.native_name(), Some(lang)));
        }
        if items.is_empty() {
            items.push(
                div()
                    .id("language-none")
                    .px(px(12.))
                    .py(px(8.))
                    .text_size(px(12.))
                    .text_color(p.text_subtle)
                    .child(format!("No installed language matches “{}”", query.trim())),
            );
        }
        let more = div()
            .id("language-more")
            .px(px(12.))
            .py(px(8.))
            .border_t_1()
            .border_color(p.divider)
            .text_size(px(12.))
            .text_color(p.accent_text)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = None;
                this.open_settings(cx);
            }))
            .child("More languages in Settings →");

        div()
            .relative()
            .child(
                ui::field("language", value, true, p)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Language, cx))),
            )
            .when(open, |d| {
                d.child(
                    deferred(
                        div()
                            .id("language-menu")
                            .absolute()
                            .top(px(44.))
                            .left_0()
                            .w_full()
                            .p(px(4.))
                            .rounded(px(8.))
                            .bg(p.raised)
                            .border_1()
                            .border_color(p.border_strong)
                            .shadow(vec![BoxShadow {
                                color: hsla(0., 0., 0., 0.5),
                                offset: point(px(0.), px(8.)),
                                blur_radius: px(24.),
                                spread_radius: px(0.),
                                inset: false,
                            }])
                            .occlude()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(Input::new(&self.language_filter))
                            .child(
                                div()
                                    .id("language-list")
                                    .flex()
                                    .flex_col()
                                    .max_h(px(240.))
                                    .overflow_y_scroll()
                                    .children(items),
                            )
                            .child(more),
                    )
                    .with_priority(1),
                )
            })
            .into_any_element()
    }
}
