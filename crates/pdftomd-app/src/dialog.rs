//! The OCR models dialog, following the design's "OCR Download" screen.

use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_ocr::catalog::{self, Pack};

use crate::app::Workspace;
use crate::models::{DialogReason, ModelsDialog, PackState};
use crate::theme::Palette;
use crate::ui::{self, ButtonStyle};

fn mb(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 100.0 { format!("{mb:.0} MB") } else { format!("{mb:.1} MB") }
}

impl Workspace {
    pub fn render_models_dialog(&self, dialog: &ModelsDialog, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if dialog.downloading { "Downloading OCR models" } else { "OCR models" };
        let intro = match &dialog.reason {
            DialogReason::ScannedPages { file, pages } => format!(
                "{file} has {pages} scanned page{}. Reading {} needs the OCR models, which are downloaded once and stay on this computer.",
                if *pages == 1 { "" } else { "s" },
                if *pages == 1 { "it" } else { "them" }
            ),
            DialogReason::OcrAlways => {
                "OCR is set to Always. Reading pages needs the OCR models, which are downloaded once and stay on this computer.".into()
            }
            DialogReason::Manage => {
                "Models are downloaded once and stay on this computer. Text recognition reads scanned pages; the others find tables, figures and formulas.".into()
            }
        };

        let rows = dialog.packs.iter().enumerate().map(|(i, (pack, state))| {
            let info = catalog::pack_info(*pack);
            let required = *pack == Pack::Text;
            let detail =
                format!("{} · ≈ {}{}", info.models, mb(info.size()), if required { "" } else { " · optional" });
            let active = matches!(state, PackState::Downloading { .. });
            let status: AnyElement = match state {
                PackState::Installed => div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.accent_text)
                    .child("✓ Ready")
                    .into_any_element(),
                PackState::Missing { selected } => {
                    let selected = *selected;
                    let pack = *pack;
                    div()
                        .id(("pack-toggle", i))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_pack(pack, cx)))
                        .child(div().text_size(px(12.)).text_color(p.text_subtle).child(if selected {
                            "Download"
                        } else {
                            "Skip"
                        }))
                        .child(checkbox(selected, p))
                        .into_any_element()
                }
                PackState::Waiting => {
                    div().text_size(px(12.)).text_color(p.text_subtle).child("Waiting").into_any_element()
                }
                PackState::Downloading { downloaded, total } => {
                    let fraction = (*downloaded as f32 / (*total).max(1) as f32).clamp(0.0, 1.0);
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(5.))
                        .w(px(150.))
                        .child(div().text_size(px(12.)).text_color(p.text_secondary).child(format!(
                            "{} of {}",
                            mb(*downloaded),
                            mb(*total)
                        )))
                        .child(progress_bar(fraction, 4., p))
                        .into_any_element()
                }
                PackState::Failed(message) => div()
                    .max_w(px(200.))
                    .text_size(px(12.))
                    .text_color(p.danger)
                    .truncate()
                    .child(format!("Failed: {message}"))
                    .into_any_element(),
            };
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(14.))
                .py(px(12.))
                .when(i > 0, |d| d.border_t_1().border_color(p.placeholder))
                .when(active, |d| d.bg(p.accent_soft.opacity(0.5)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(info.title))
                        .child(div().text_size(px(12.)).text_color(p.text_subtle).child(detail)),
                )
                .child(status)
        });

        let (done, total) = dialog.overall();
        let footer_progress = dialog.downloading.then(|| {
            let speed = dialog.started.map(|s| done as f64 / s.elapsed().as_secs_f64().max(0.5)).unwrap_or(0.0);
            let eta = if speed > 0.0 { ((total.saturating_sub(done)) as f64 / speed).ceil() as u64 } else { 0 };
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_secondary)
                                .child(format!("{} of {} · {}/s", mb(done), mb(total), mb(speed as u64))),
                        )
                        .child(div().text_size(px(12.)).text_color(p.text_subtle).child(if eta > 0 {
                            format!("about {eta} s left")
                        } else {
                            String::new()
                        })),
                )
                .child(progress_bar(done as f32 / total.max(1) as f32, 6., p))
        });

        let selected_size = dialog.total_selected()
            + dialog
                .packs
                .iter()
                .filter(|(_, s)| matches!(s, PackState::Failed(_)))
                .map(|(pk, _)| catalog::pack_info(*pk).size())
                .sum::<u64>();
        let any_failed = dialog.packs.iter().any(|(_, s)| matches!(s, PackState::Failed(_)));
        let buttons = if dialog.downloading {
            div()
                .flex()
                .gap(px(8.))
                .child(
                    ui::button("dl-cancel", "Cancel", ButtonStyle::Ghost, p)
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_download(cx))),
                )
                .child(
                    ui::button("dl-hide", "Run in background", ButtonStyle::Secondary, p)
                        .on_click(cx.listener(|this, _, _, cx| this.hide_models_dialog(cx))),
                )
        } else {
            let skip_label = if dialog.then_convert { "Convert without OCR" } else { "Close" };
            let go_label = if selected_size == 0 {
                if dialog.then_convert { "Convert".to_string() } else { "Done".to_string() }
            } else if any_failed {
                format!("Retry · {}", mb(selected_size))
            } else {
                format!("Download {}", mb(selected_size))
            };
            div()
                .flex()
                .gap(px(8.))
                .child(
                    ui::button("dl-skip", skip_label, ButtonStyle::Ghost, p)
                        .on_click(cx.listener(|this, _, window, cx| this.skip_models(window, cx))),
                )
                .child(
                    ui::button("dl-go", go_label, ButtonStyle::Primary, p)
                        .on_click(cx.listener(|this, _, window, cx| this.start_download(window, cx))),
                )
        };

        // Scrim covering the window, with the dialog centred on it.
        div()
            .id("models-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., if p.surface.l < 0.5 { 0.65 } else { 0.4 }))
            .occlude()
            .child(
                div()
                    .id("models-dialog")
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .w(px(540.))
                    .pt(px(24.))
                    .px(px(24.))
                    .pb(px(20.))
                    .rounded(px(12.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .shadow(vec![BoxShadow {
                        color: hsla(0., 0., 0., 0.25),
                        offset: point(px(0.), px(16.)),
                        blur_radius: px(48.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                    .child(
                        div()
                            .flex()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(40.))
                                    .rounded_full()
                                    .bg(p.accent_soft)
                                    .text_color(p.accent_text)
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("↓"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .flex_1()
                                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(title))
                                    .child(div().line_height(px(20.)).text_color(p.text_muted).child(intro)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(p.border)
                            .overflow_hidden()
                            .children(rows),
                    )
                    .child(self.render_gpu_option(p, cx))
                    .children(footer_progress)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .pt(px(4.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(p.text_subtle)
                                    .child(format!("Stored in {}", self.models.dir.display())),
                            )
                            .child(buttons),
                    ),
            )
    }
}

impl Workspace {
    /// "Use the GPU when available", with the GPU that would be used.
    fn render_gpu_option(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let gpu = pdftomd_ocr::gpu_name();
        let detail = match gpu {
            Some(name) => format!("{name} · DirectML. Falls back to the CPU if the GPU can't run a model."),
            None => "No compatible GPU found on this computer; models run on the CPU.".to_string(),
        };
        let checked = self.models.use_gpu && gpu.is_some();
        div()
            .id("gpu-option")
            .flex()
            .gap(px(12.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .bg(p.sidebar)
            .when(gpu.is_some(), |d| d.cursor_pointer().on_click(cx.listener(|this, _, _, cx| this.toggle_gpu(cx))))
            .when(gpu.is_none(), |d| d.opacity(0.6))
            .child(div().pt(px(2.)).child(checkbox(checked, p)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .flex_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Use the GPU when available"))
                    .child(div().text_size(px(12.)).line_height(px(18.)).text_color(p.text_subtle).child(detail)),
            )
    }
}

fn checkbox(checked: bool, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(16.))
        .rounded(px(4.))
        .border_1()
        .border_color(if checked { p.accent } else { p.text_faint })
        .when(checked, |d| d.bg(p.accent).text_color(p.on_accent).text_size(px(11.)).child("✓"))
}

pub fn progress_bar(fraction: f32, height: f32, p: &Palette) -> Div {
    div()
        .h(px(height))
        .w_full()
        .rounded(px(height / 2.))
        .bg(p.border)
        .overflow_hidden()
        .child(div().h_full().w(relative(fraction.clamp(0.01, 1.0))).rounded(px(height / 2.)).bg(p.accent))
}
