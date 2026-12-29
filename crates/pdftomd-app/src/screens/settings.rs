//! Settings (screen 01c): OCR models, language models, GPU and the editor
//! used by "Open in …". Shown over any screen.

use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_ocr::catalog::{self, Pack};
use pdftomd_ocr::{Language, LanguageSupport, gpu_name};

use crate::app::{Menu, Workspace};
use crate::editors;
use crate::models::{Notice, PackState};
use crate::theme::Palette;
use crate::ui::{self, ButtonStyle};

/// What a model or language row shows on its right.
fn pack_action(
    id: impl Into<SharedString>,
    pack: Pack,
    state: PackState,
    p: &Palette,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let id: SharedString = id.into();
    match state {
        PackState::Installed => div()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.accent_text)
            .child("✓ Installed")
            .into_any_element(),
        PackState::Downloading { downloaded, total, .. } => div()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(6.))
            .w(px(170.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(p.text_secondary)
                    .child(format!("{} of {}", ui::megabytes(downloaded), ui::megabytes(total)))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-cancel")))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.cancel_pack_download(pack, cx)))
                            .child("Cancel"),
                    ),
            )
            .child(ui::progress_bar(downloaded as f32 / total.max(1) as f32, 4., p))
            .into_any_element(),
        PackState::NotInstalled | PackState::Failed(_) => {
            let label = if matches!(state, PackState::Failed(_)) { "Retry" } else { "Download" };
            ui::button(id, label, ButtonStyle::Secondary, p)
                .px(px(14.))
                .py(px(7.))
                .on_click(cx.listener(move |this, _, window, cx| this.download_pack(pack, window, cx)))
                .into_any_element()
        }
    }
}

impl Workspace {
    pub fn render_settings(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let notice = self.models.notice.clone();

        let mut model_rows: Vec<AnyElement> = Vec::new();
        for (i, pack) in Pack::MODELS.into_iter().enumerate() {
            let info = catalog::pack_info(pack);
            let state = self.models.state(pack);
            let active = matches!(state, PackState::Downloading { .. });
            let row = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(16.))
                .py(px(13.))
                .when(i > 0, |d| d.border_t_1().border_color(p.divider))
                .when(active, |d| d.bg(p.accent_soft.opacity(0.6)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .flex_1()
                        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(info.title))
                        .child(div().text_size(px(12.)).text_color(p.text_subtle).child(format!(
                            "{} · {}",
                            info.models,
                            ui::megabytes(info.size())
                        )))
                        .when_some(
                            match &state {
                                PackState::Failed(m) => Some(m.clone()),
                                _ => None,
                            },
                            |d, m| d.child(div().text_size(px(11.)).text_color(p.danger).truncate().child(m)),
                        ),
                )
                .child(pack_action(format!("model-{i}"), pack, state, p, cx));
            model_rows.push(row.into_any_element());
        }

        let query = self.language_search.read(cx).value().to_string();
        let results = crate::models::search_languages(&query, |l| self.models.reads(l), false);
        let installed_count = Language::ALL.iter().filter(|l| self.models.reads(**l)).count();
        let available_count = Language::ALL.iter().filter(|l| l.support() != LanguageSupport::Unavailable).count();
        let show_basic_note = results.iter().any(|l| l.is_basic());
        let mut language_rows: Vec<AnyElement> = Vec::with_capacity(results.len());
        for (i, lang) in results.iter().copied().enumerate() {
            language_rows.push(self.language_row(i, lang, p, cx));
        }
        if language_rows.is_empty() {
            language_rows.push(
                div()
                    .px(px(14.))
                    .py(px(14.))
                    .text_size(px(12.))
                    .text_color(p.text_subtle)
                    .child(format!("No language matches “{}”", query.trim()))
                    .into_any_element(),
            );
        }

        let notice_banner = notice.map(|n| self.render_notice(&n, p, cx));
        let editor_picker = self.editor_picker(p, cx);
        let gpu = gpu_name();
        let gpu_on = self.models.use_gpu && gpu.is_some();
        let gpu_detail = match gpu {
            Some(name) => format!("{name} · DirectML"),
            None => "No compatible GPU found".to_string(),
        };

        let dialog = div()
            .id("settings-dialog")
            .flex()
            .flex_col()
            .gap(px(18.))
            .w(px(760.))
            .max_h(relative(0.94))
            .overflow_y_scroll()
            .pt(px(24.))
            .px(px(28.))
            .pb(px(22.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(vec![BoxShadow {
                color: hsla(0., 0., 0., 0.6),
                offset: point(px(0.), px(24.)),
                blur_radius: px(64.),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(div().flex_1().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).child("Settings"))
                    .child(
                        div()
                            .id("settings-close")
                            .px(px(6.))
                            .text_size(px(15.))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.close_settings(cx)))
                            .child("✕"),
                    ),
            )
            .children(notice_banner)
            .child(
                div().flex().flex_col().gap(px(10.)).child(ui::section_heading("OCR MODELS", p)).child(
                    div()
                        .flex()
                        .flex_col()
                        .rounded(px(10.))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border)
                        .overflow_hidden()
                        .children(model_rows),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div().flex().child(div().flex_1().child(ui::section_heading("LANGUAGES", p))).child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.text_subtle)
                                .child(format!("{installed_count} installed · {available_count} available")),
                        ),
                    )
                    .child(
                        Input::new(&self.language_search).prefix(
                            div()
                                .text_size(px(13.))
                                .text_color(p.text_subtle)
                                .font_family("Segoe MDL2 Assets")
                                .child("\u{E721}"),
                        ),
                    )
                    .child(
                        div()
                            .id("language-results")
                            .flex()
                            .flex_col()
                            .h(px(246.))
                            .overflow_y_scroll()
                            .rounded(px(10.))
                            .bg(p.bg)
                            .border_1()
                            .border_color(p.border)
                            .children(language_rows),
                    )
                    .when(show_basic_note, |d| {
                        d.child(ui::basic_note(format!("Read by Tesseract: {}", crate::models::BASIC_QUALITY), p))
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(10.))
                            .child(ui::section_heading("PERFORMANCE", p))
                            .child(
                                div()
                                    .id("gpu-toggle")
                                    .flex()
                                    .gap(px(10.))
                                    .px(px(12.))
                                    .py(px(11.))
                                    .rounded(px(8.))
                                    .bg(p.bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .when(gpu.is_some(), |d| {
                                        d.cursor_pointer().on_click(cx.listener(|this, _, _, cx| this.toggle_gpu(cx)))
                                    })
                                    .when(gpu.is_none(), |d| d.opacity(0.6))
                                    .child(ui::checkbox(gpu_on, p))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child("Use the GPU when available"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(p.text_subtle)
                                                    .truncate()
                                                    .child(gpu_detail),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(10.))
                            .child(ui::section_heading("OPEN MARKDOWN WITH", p))
                            .child(editor_picker),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pt(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(p.text_subtle)
                            .child(self.models.dir.display().to_string()),
                    )
                    .child(
                        ui::button("settings-done", "Done", ButtonStyle::Primary, p)
                            .on_click(cx.listener(|this, _, _, cx| this.close_settings(cx))),
                    ),
            );

        div()
            .id("settings-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.65))
            .occlude()
            .child(dialog)
    }

    /// Shown when a conversion is waiting for the text model.
    /// One row of the language list: names, the model that reads it, and
    /// its state (installed, Get, progress, or no model).
    fn language_row(&self, index: usize, lang: Language, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let support = lang.support();
        let model = match support {
            LanguageSupport::BuiltIn => "Main model".to_string(),
            LanguageSupport::Pack(pack) if self.models.has(pack) => catalog::pack_info(pack).title.to_string(),
            LanguageSupport::Pack(pack) => {
                let info = catalog::pack_info(pack);
                format!("{} · {}", info.title, ui::megabytes(info.size()))
            }
            LanguageSupport::Unavailable => String::new(),
        };
        let installed = || {
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent_text)
                .child("✓ Installed")
                .into_any_element()
        };
        let action = match support {
            LanguageSupport::BuiltIn => installed(),
            LanguageSupport::Unavailable => {
                div().text_size(px(12.)).text_color(p.text_muted).child("No model yet").into_any_element()
            }
            LanguageSupport::Pack(pack) => match self.models.state(pack) {
                PackState::Installed => installed(),
                PackState::Downloading { downloaded, total, .. } => div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(p.text_secondary)
                    .child(format!("{}%", downloaded * 100 / total.max(1)))
                    .child(
                        div()
                            .id(("lang-cancel", index))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.cancel_pack_download(pack, cx)))
                            .child("Cancel"),
                    )
                    .into_any_element(),
                state @ (PackState::NotInstalled | PackState::Failed(_)) => {
                    let label = if matches!(state, PackState::Failed(_)) { "Retry" } else { "Get" };
                    let hover = p.accent_hover;
                    let on_accent = p.on_accent;
                    div()
                        .id(("lang-get", index))
                        .px(px(12.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .bg(p.accent_soft)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover).text_color(on_accent))
                        .on_click(cx.listener(move |this, _, window, cx| this.download_pack(pack, window, cx)))
                        .child(label)
                        .into_any_element()
                }
            },
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .py(px(10.))
            .border_b_1()
            .border_color(p.divider)
            .when(support == LanguageSupport::Unavailable, |d| d.opacity(0.6))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(lang.name()))
                    .child(div().text_size(px(12.)).text_color(p.text_subtle).truncate().child(lang.native_name()))
                    .when(lang.is_basic(), |d| d.child(ui::basic_chip(p))),
            )
            .child(div().text_size(px(12.)).text_color(p.text_subtle).child(model))
            .child(div().flex().justify_end().w(px(104.)).child(action))
            .into_any_element()
    }

    fn render_notice(&self, notice: &Notice, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let text = match notice {
            Notice::ScannedPages { file, pages } => format!(
                "{file} has {pages} scanned page{}. Download Text recognition to read {}.",
                if *pages == 1 { "" } else { "s" },
                if *pages == 1 { "it" } else { "them" }
            ),
            Notice::OcrAlways => "OCR is set to Always. Download Text recognition to convert.".to_string(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(10.))
            .bg(p.accent_soft)
            .child(div().flex_1().text_color(p.text).child(text))
            .child(
                ui::button("convert-without-ocr", "Convert without OCR", ButtonStyle::Ghost, p)
                    .py(px(6.))
                    .on_click(cx.listener(|this, _, window, cx| this.convert_without_ocr(window, cx))),
            )
            .into_any_element()
    }

    fn editor_picker(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let open = self.menu == Some(Menu::Editor);
        let choices = editors::available(Some(&self.editor));
        let hover = p.hover;
        let mut items: Vec<AnyElement> = choices
            .into_iter()
            .enumerate()
            .map(|(i, choice)| {
                let label = choice.label();
                div()
                    .id(("editor-item", i))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_editor(choice.clone(), cx)))
                    .child(label)
                    .into_any_element()
            })
            .collect();
        items.push(
            div()
                .id("editor-custom")
                .px(px(12.))
                .py(px(8.))
                .rounded(px(6.))
                .text_color(p.text_muted)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(|this, _, window, cx| this.choose_custom_editor(window, cx)))
                .child("Choose another program…")
                .into_any_element(),
        );

        div()
            .relative()
            .child(
                ui::field("editor", self.editor.label(), true, p)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Editor, cx))),
            )
            .when(open, |d| {
                d.child(
                    deferred(
                        div()
                            .id("editor-menu")
                            .absolute()
                            .bottom(px(44.))
                            .left_0()
                            .w_full()
                            .p(px(4.))
                            .rounded(px(8.))
                            .bg(p.raised)
                            .border_1()
                            .border_color(p.border_strong)
                            .occlude()
                            .children(items),
                    )
                    .with_priority(2),
                )
            })
            .into_any_element()
    }
}
