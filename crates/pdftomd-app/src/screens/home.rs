//! Screen 01: the file picker, with recent conversions once there are any.

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{OpenFile, Workspace, display_name};
use crate::store::{RecentFile, relative_day};
use crate::theme::Palette;
use crate::ui::{self, ButtonStyle};

impl Workspace {
    pub fn render_home(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let recents = self.store.converted_recents();
        let error = self.error.clone();
        let (accent, accent_soft) = (p.accent, p.accent_soft);
        let choose = ui::button("choose", "Choose PDF…", ButtonStyle::Primary, p)
            .on_click(cx.listener(|this, _, window, cx| this.open_file(&OpenFile, window, cx)));

        if recents.is_empty() {
            // 01a: first run.
            return div()
                .id("home")
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(20.))
                .child(
                    div()
                        .id("drop-zone")
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(16.))
                        .w(px(600.))
                        .pt(px(56.))
                        .pb(px(48.))
                        .px(px(48.))
                        .rounded(px(18.))
                        .bg(p.card)
                        .border_2()
                        .border_dashed()
                        .border_color(p.drop_border)
                        .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(accent).bg(accent_soft))
                        .child(ui::app_mark(72., p))
                        .child(
                            div()
                                .text_size(px(24.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Turn a PDF into Markdown"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .pt(px(12.))
                                .child(choose.px(px(22.)).py(px(11.)))
                                .child(div().text_size(px(12.)).text_color(p.text_subtle).child("Ctrl + O")),
                        ),
                )
                .when_some(error, |d, e| d.child(div().text_color(p.danger).child(e)))
                .child(div().text_size(px(12.)).text_color(p.text_subtle).child("Works offline"))
                .into_any_element();
        }

        // 01b: drop bar and recents.
        let now = crate::store::now();
        let mut rows = Vec::with_capacity(recents.len());
        for (i, r) in recents.into_iter().enumerate() {
            rows.push(self.recent_row(i, r, now, p, cx));
        }
        div()
            .id("home")
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .gap(px(36.))
            .pt(px(72.))
            .pb(px(40.))
            .overflow_y_scroll()
            .child(
                div()
                    .id("drop-bar")
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .w(px(760.))
                    .p(px(20.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_2()
                    .border_dashed()
                    .border_color(p.drop_border)
                    .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(accent).bg(accent_soft))
                    .child(ui::app_mark(48., p))
                    .child(div().flex_1().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("Drop a PDF here"))
                    .child(choose),
            )
            .when_some(error, |d, e| d.child(div().w(px(760.)).text_color(p.danger).child(e)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .w(px(760.))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Recent conversions"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded(px(12.))
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border)
                            .overflow_hidden()
                            .children(rows),
                    ),
            )
            .into_any_element()
    }

    /// Design component "RecentRow".
    fn recent_row(
        &self,
        index: usize,
        recent: RecentFile,
        now: u64,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = recent.path.clone();
        let folder = recent.path.parent().map(|f| f.display().to_string()).unwrap_or_default();
        let md_name = display_name(&recent.path.with_extension("md"));
        let hover = p.raised;
        div()
            .id(("recent", index))
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(18.))
            .py(px(14.))
            .when(index > 0, |d| d.border_t_1().border_color(p.divider))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _, window, cx| this.open_converted(path.clone(), window, cx)))
            .child(ui::pdf_badge(30., 38., p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(display_name(&recent.path)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .min_w_0()
                            .child(div().text_size(px(12.)).text_color(p.text_subtle).truncate().child(folder))
                            .child(
                                ui::chip(format!("✓ {md_name}"), p.accent_text, p.accent_soft)
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                    ),
            )
            .child(div().text_size(px(12.)).text_color(p.text_muted).child(relative_day(recent.when, now)))
            .child(div().text_size(px(20.)).text_color(p.text_subtle).child("›"))
            .into_any_element()
    }
}
