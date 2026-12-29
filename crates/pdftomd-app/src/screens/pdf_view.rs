//! The scrolling PDF viewer (Done screen, left half): renders only the
//! visible pages, with zoom and sideways scrolling when zoomed in.

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::Workspace;
use crate::theme::{Palette, palette};

impl Workspace {
    pub fn render_pdf_viewer(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(doc) = self.document.as_ref() else { return div().into_any_element() };
        let page_count = doc.info.page_count as usize;
        let aspect = doc.aspect();
        let name = doc.name.clone();
        let pane_width = (window.viewport_size().width / 2.0 - px(48.)).max(px(200.));
        let page_width = pane_width * self.zoom;
        let page_height = page_width * aspect;
        let row_width = (page_width + px(48.)).max(pane_width + px(48.));
        let current = (self.current_page + 1).min(page_count as u32);
        let zoom_label = format!("{}%", (self.zoom * 100.0).round());

        let zoom_button = |id: &'static str, glyph: &'static str, delta: f32| {
            let hover = p.hover;
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded(px(5.))
                .text_color(p.text_muted)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| this.zoom_by(delta, cx)))
                .child(glyph)
        };

        let list = uniform_list(
            "pdf-pages",
            page_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                this.current_page = range.start as u32;
                this.request_pages(range.start..(range.end + 2).min(page_count), cx);
                let p = palette(cx).clone();
                let doc = this.document.as_ref();
                range
                    .map(|index| {
                        let image = doc.and_then(|d| d.pages.get(&(index as u32)).cloned());
                        div().w(row_width).flex().justify_center().py(px(12.)).child(
                            div()
                                .w(page_width)
                                .h(page_height)
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(gpui::white())
                                .shadow(vec![BoxShadow {
                                    color: hsla(0., 0., 0., 0.5),
                                    offset: point(px(0.), px(8.)),
                                    blur_radius: px(24.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                                .map(|d| match image {
                                    Some(image) => d.child(img(image).size_full().object_fit(ObjectFit::Contain)),
                                    None => d.child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.text_subtle)
                                            .child(format!("Page {}", index + 1)),
                                    ),
                                }),
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.pdf_scroll)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .flex_1();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(p.chrome)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .h(px(42.))
                    .pl(px(18.))
                    .pr(px(14.))
                    .bg(p.bg)
                    .border_b_1()
                    .border_color(p.raised)
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("PDF"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(p.text_subtle)
                            .child(format!("{name}  ·  Page {current} of {page_count}")),
                    )
                    .child(zoom_button("zoom-out", "−", -0.1))
                    .child(div().w(px(40.)).text_center().text_size(px(12.)).text_color(p.text_muted).child(zoom_label))
                    .child(zoom_button("zoom-in", "+", 0.1)),
            )
            .child(list)
            .into_any_element()
    }
}
