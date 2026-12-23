//! Rendering of the main window, region by region, following the design.

use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use pdftomd_core::{ImageFormat, LogLevel, OcrMode, ReadingOrder};

use crate::app::*;
use crate::store::{RecentStatus, relative_day};
use crate::theme::{Palette, UI_FONT, palette};
use crate::ui::{self, ButtonStyle};
use pdftomd_ocr::Pack;

const SIDEBAR_WIDTH: f32 = 288.;

/// Outlines the region being read on a page, with its label underneath.
fn focus_overlay(focus: &pdftomd_core::Focus, page_w: Pixels, page_h: Pixels, p: &Palette) -> impl IntoElement {
    let b = &focus.bbox;
    let (x, y) = (page_w * b.x0.clamp(0.0, 1.0), page_h * b.y0.clamp(0.0, 1.0));
    let (w, h) = (page_w * (b.x1 - b.x0).clamp(0.0, 1.0), page_h * (b.y1 - b.y0).clamp(0.0, 1.0));
    let whole_page = b.x1 - b.x0 > 0.95 && b.y1 - b.y0 > 0.95;
    div()
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .h(h)
        .border_2()
        .border_color(p.accent)
        .bg(p.accent.opacity(0.07))
        .rounded(px(4.))
        .child(
            div()
                .absolute()
                .left(px(0.))
                .when(whole_page, |d| d.top(px(6.)).left(px(6.)))
                .when(!whole_page, |d| d.bottom(px(-24.)))
                .px(px(8.))
                .py(px(3.))
                .rounded(px(4.))
                .bg(p.accent)
                .text_color(p.on_accent)
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child(focus.label.clone()),
        )
}
const CHROME_FONT: &str = "Segoe MDL2 Assets";

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx).clone();
        let main = if self.document.is_some() {
            self.render_workspace(&p, window, cx).into_any_element()
        } else {
            self.render_start(&p, cx).into_any_element()
        };

        div()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::open_file))
            .on_action(cx.listener(Self::save_markdown))
            .on_action(cx.listener(Self::convert))
            .on_action(cx.listener(Self::toggle_theme))
            .on_action(cx.listener(Self::close_file))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(path) = paths.paths().first() {
                    this.load_document(path.clone(), window, cx);
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface)
            .font_family(UI_FONT)
            .text_size(px(13.))
            .text_color(p.text)
            .child(self.render_title_bar(&p, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(&p, cx))
                    .child(div().flex().flex_col().flex_1().min_w_0().child(main)),
            )
            .child(self.render_status_bar(&p))
            .relative()
            .when_some(self.models.dialog.as_ref().filter(|d| d.visible), |root, dialog| {
                root.child(self.render_models_dialog(dialog, &p, cx))
            })
    }
}

impl Workspace {
    // ----- Title bar -----------------------------------------------------------

    fn render_title_bar(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let file_name = self.document.as_ref().map(|d| d.name.clone());
        let control = |id: &'static str, glyph: &'static str, area: WindowControlArea, close: bool| {
            let hover_bg = if close { rgb(0xC42B1C).into() } else { p.hover };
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
        let theme_glyph = if self.appearance.is_dark() { "\u{E706}" } else { "\u{E708}" };

        div()
            .id("title-bar")
            .flex()
            .flex_none()
            .items_center()
            .h(px(40.))
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.border)
            // Only this part drags the window: Windows treats a drag area as
            // the caption, so buttons inside one would never get clicks.
            .child(
                div()
                    .id("title-drag")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .pl(px(14.))
                    .gap(px(10.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(ui::app_mark(20., p))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("PDF2MD"))
                    .when_some(file_name, |d, name| {
                        d.child(div().text_color(p.text_faint).child("/"))
                            .child(div().text_color(p.text_muted).truncate().child(name))
                    }),
            )
            .child(
                div()
                    .id("theme-toggle")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded(px(6.))
                    .font_family(CHROME_FONT)
                    .text_size(px(13.))
                    .text_color(p.text_muted)
                    .cursor_pointer()
                    .hover({
                        let hover = p.hover;
                        move |s| s.bg(hover)
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(&ToggleTheme, window, cx)))
                    .child(theme_glyph),
            )
            .child(
                div()
                    .flex()
                    .h_full()
                    .ml(px(6.))
                    .child(control("win-min", "\u{E921}", WindowControlArea::Min, false))
                    .child(control("win-max", "\u{E922}", WindowControlArea::Max, false))
                    .child(control("win-close", "\u{E8BB}", WindowControlArea::Close, true)),
            )
    }

    // ----- Sidebar -------------------------------------------------------------

    fn render_sidebar(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.is_converting();
        let has_doc = self.document.is_some();
        let options_enabled = has_doc && !busy;

        let document_card = match &self.document {
            Some(doc) => div()
                .flex()
                .items_center()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(ui::pdf_badge(32., 40., false, p))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(doc.name.clone()))
                        .child(div().text_size(px(12.)).text_color(p.text_subtle).child(doc.size_label.clone())),
                ),
            None => div()
                .flex()
                .items_center()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(ui::pdf_badge(32., 40., true, p))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.text_subtle).child("No PDF open"))
                        .child(
                            div().text_size(px(12.)).text_color(p.text_subtle).child("Choose a file to see its pages"),
                        ),
                ),
        };

        let section = |heading: &'static str, body: AnyElement, enabled: bool| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .when(!enabled, |d| d.opacity(0.45))
                .child(ui::section_heading(heading, p))
                .child(body)
        };

        let ocr_index = match self.options.ocr_mode {
            OcrMode::Auto => 0,
            OcrMode::Always => 1,
            OcrMode::Off => 2,
        };
        let order_index = match self.options.reading_order {
            ReadingOrder::Auto => 0,
            ReadingOrder::PdfOrder => 1,
        };
        let format_index = match self.options.image_format {
            ImageFormat::Png => 0,
            ImageFormat::Jpeg => 1,
        };
        let this = cx.entity();

        div()
            .id("sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .gap(px(22.))
            .p(px(18.))
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(ui::section_heading("DOCUMENT", p))
                    .child(document_card)
                    .when(has_doc, |d| {
                        d.child(ui::disabled(
                            ui::button("open-another", "Open another PDF…", ButtonStyle::Secondary, p).w_full().when(
                                !busy,
                                |b| {
                                    b.on_click(cx.listener(|this, _, window, cx| this.open_file(&OpenFile, window, cx)))
                                },
                            ),
                            busy,
                        ))
                    }),
            )
            .child(section(
                "OCR",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(ui::segmented("ocr", &["Auto", "Always", "Off"], ocr_index, options_enabled, p, {
                        let this = this.clone();
                        move |i, _, cx| this.update(cx, |this, cx| this.set_ocr_mode(i, cx))
                    }))
                    .child(self.render_models_status(p, cx))
                    .into_any_element(),
                true,
            ))
            .child(section(
                "TABLES & FORMULAS",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(ui::segmented(
                        "layout",
                        &["Detect", "Skip"],
                        if self.options.detect_layout { 0 } else { 1 },
                        options_enabled && self.models.has(Pack::Layout),
                        p,
                        {
                            let this = this.clone();
                            move |i, _, cx| this.update(cx, |this, cx| this.set_detect_layout(i, cx))
                        },
                    ))
                    .when(!self.models.has(Pack::Layout), |d| {
                        d.child(ui::help_text("Needs the optional Layout and tables models.", p))
                    })
                    .into_any_element(),
                true,
            ))
            .child(section(
                "READING ORDER",
                ui::segmented("order", &["Detect columns", "PDF order"], order_index, options_enabled, p, {
                    let this = this.clone();
                    move |i, _, cx| this.update(cx, |this, cx| this.set_reading_order(i, cx))
                })
                .into_any_element(),
                true,
            ))
            .child(section(
                "PAGES",
                Input::new(&self.page_range).disabled(!options_enabled).into_any_element(),
                options_enabled,
            ))
            .child(section(
                "IMAGE FORMAT",
                ui::segmented("format", &["PNG", "JPEG"], format_index, options_enabled, p, {
                    let this = this.clone();
                    move |i, _, cx| this.update(cx, |this, cx| this.set_image_format(i, cx))
                })
                .into_any_element(),
                true,
            ))
            .child(section("PASSWORD", Input::new(&self.password).disabled(busy).into_any_element(), !busy))
            .child(div().flex_1().min_h(px(12.)))
            .child(self.render_convert_footer(p, cx))
    }

    /// Which OCR models are installed, with a link to the models dialog.
    fn render_models_status(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let m = &self.models;
        let downloading = m.dialog.as_ref().filter(|d| d.downloading).map(|d| {
            let (done, total) = d.overall();
            (done * 100 / total.max(1)) as u32
        });
        let text = match downloading {
            Some(pct) => format!("Downloading models… {pct}%"),
            None if m.has(Pack::Text) => {
                let mut extras = Vec::new();
                if m.has(Pack::Layout) {
                    extras.push("tables");
                }
                if m.has(Pack::Math) {
                    extras.push("formulas");
                }
                if extras.is_empty() {
                    "Scanned pages are read with the local OCR model.".to_string()
                } else {
                    format!("Scanned pages, {} are read with local models.", extras.join(" and "))
                }
            }
            None => "Scanned pages need the OCR models (≈ 31 MB).".to_string(),
        };
        let link = if downloading.is_some() {
            "Show"
        } else if m.has(Pack::Text) {
            "Manage models…"
        } else {
            "Get models…"
        };
        let hover = p.accent_hover;
        div().flex().flex_col().gap(px(4.)).child(ui::help_text(text, p)).child(
            div()
                .id("manage-models")
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent_text)
                .cursor_pointer()
                .hover(move |s| s.text_color(hover))
                .on_click(
                    cx.listener(|this, _, _, cx| {
                        this.open_models_dialog(crate::models::DialogReason::Manage, false, cx)
                    }),
                )
                .child(link),
        )
    }

    fn render_convert_footer(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = div().flex().flex_col().gap(px(8.));
        if self.checking_scan {
            return footer
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Preparing"))
                .child(ui::help_text("Checking for scanned pages…", p));
        }
        match &self.conversion {
            Conversion::Running { done, total, step, .. } => {
                let fraction = if *total > 0 { *done as f32 / *total as f32 } else { 0.0 };
                footer
                    .child(
                        div().flex().child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child("Converting")).when(
                            *total > 0,
                            |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.text_muted)
                                        .child(format!("{done} / {total} pages")),
                                )
                            },
                        ),
                    )
                    .child(
                        div()
                            .h(px(6.))
                            .w_full()
                            .rounded(px(3.))
                            .bg(p.border)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(fraction.max(0.02))).rounded(px(3.)).bg(p.accent)),
                    )
                    .child(ui::help_text(step.clone(), p))
                    .child(
                        ui::button("cancel", "Cancel", ButtonStyle::Secondary, p)
                            .w_full()
                            .py(px(10.))
                            .mt(px(6.))
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_conversion(cx))),
                    )
                    .child(ui::help_text("You can scroll and read the result while it converts.", p))
            }
            _ => {
                let has_doc = self.document.is_some();
                let help = match &self.document {
                    Some(doc) => format!(
                        "Saves {} and its images beside the PDF.",
                        doc.path.with_extension("md").file_name().unwrap_or_default().to_string_lossy()
                    ),
                    None => "Open a PDF to convert it.".into(),
                };
                footer
                    .child(ui::disabled(
                        ui::button("convert", "Convert to Markdown", ButtonStyle::Primary, p)
                            .w_full()
                            .py(px(10.))
                            .when(has_doc, |b| {
                                b.on_click(cx.listener(|this, _, window, cx| this.convert(&Convert, window, cx)))
                            }),
                        !has_doc,
                    ))
                    .child(ui::help_text(help, p))
            }
        }
    }

    // ----- Start screen --------------------------------------------------------

    fn render_start(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = p.accent;
        let accent_soft = p.accent_soft;
        let now = crate::store::now();
        let recent: Vec<_> = self.store.recent.iter().filter(|r| r.path.exists()).take(5).cloned().collect();

        div()
            .id("start")
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(28.))
            .p(px(40.))
            .bg(p.chrome)
            .overflow_y_scroll()
            .child(
                div()
                    .id("drop-zone")
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(14.))
                    .w(px(560.))
                    .pt(px(44.))
                    .pb(px(40.))
                    .px(px(40.))
                    .rounded(px(14.))
                    .bg(p.surface)
                    .border_2()
                    .border_dashed()
                    .border_color(p.drop_border)
                    .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(accent).bg(accent_soft))
                    .child(ui::app_mark(64., p))
                    .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("Drop a PDF here"))
                    .child(
                        div()
                            .w(px(400.))
                            .text_center()
                            .line_height(px(20.))
                            .text_color(p.text_muted)
                            .child("Digital and scanned PDFs become clean Markdown with tables, images and formulas."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .pt(px(8.))
                            .child(
                                ui::button("choose", "Choose PDF…", ButtonStyle::Primary, p)
                                    .px(px(18.))
                                    .py(px(9.))
                                    .on_click(cx.listener(|this, _, window, cx| this.open_file(&OpenFile, window, cx))),
                            )
                            .child(div().text_size(px(12.)).text_color(p.text_subtle).child("Ctrl+O")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.text_subtle)
                            .child("Everything runs on this computer. Nothing is uploaded."),
                    ),
            )
            .when(!recent.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .w(px(560.))
                        .child(div().mb(px(6.)).child(ui::section_heading("RECENT", p)))
                        .children(recent.into_iter().enumerate().map(|(i, r)| {
                            let path = r.path.clone();
                            let folder = r.path.parent().map(|f| f.display().to_string()).unwrap_or_default();
                            let (status, status_color) = match r.status {
                                RecentStatus::Converted => ("Converted", p.accent_text),
                                RecentStatus::ConvertedWithOcr => ("Converted with OCR", p.text_subtle),
                                RecentStatus::Opened => ("Opened", p.text_subtle),
                            };
                            let hover = p.row_hover;
                            div()
                                .id(("recent", i))
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .px(px(12.))
                                .py(px(9.))
                                .rounded(px(8.))
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(
                                    cx.listener(move |this, _, window, cx| {
                                        this.load_document(path.clone(), window, cx)
                                    }),
                                )
                                .child(ui::pdf_badge(24., 30., false, p))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .truncate()
                                                .child(display_name(&r.path)),
                                        )
                                        .child(
                                            div().text_size(px(11.)).text_color(p.text_subtle).truncate().child(folder),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(status_color)
                                        .child(format!("{status} · {}", relative_day(r.when, now))),
                                )
                        })),
                )
            })
    }

    // ----- Workspace (PDF + Markdown + log) ------------------------------------

    fn render_workspace(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_pdf_pane(p, window, cx))
                    .child(div().w(px(1.)).h_full().bg(p.border))
                    .child(self.render_markdown_pane(p, cx)),
            )
            .child(self.render_log(p, cx))
    }

    fn pane_header(p: &Palette) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(40.))
            .pl(px(16.))
            .pr(px(10.))
            .bg(p.surface)
            .border_b_1()
            .border_color(p.border)
    }

    fn render_pdf_pane(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(doc) = self.document.as_ref() else { return div() };
        let page_count = doc.info.page_count as usize;
        let aspect = doc.aspect();
        let pane_width = ((window.viewport_size().width - px(SIDEBAR_WIDTH)) / 2.0 - px(48.)).max(px(200.));
        let page_width = pane_width * self.zoom;
        let page_height = page_width * aspect;
        // Wider than the pane when zoomed in; the list then scrolls sideways.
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
                // Render a little ahead of the visible pages.
                let ahead = range.start..(range.end + 2).min(page_count);
                this.request_pages(ahead, cx);
                let p = palette(cx).clone();
                let doc = this.document.as_ref();
                range
                    .map(|index| {
                        let image = doc.and_then(|d| d.pages.get(&(index as u32)).cloned());
                        let focus = this.focus_region.as_ref().filter(|f| f.page == index as u32 + 1).cloned();
                        let failed = doc.is_some_and(|d| d.failed.contains(&(index as u32)));
                        div().w(row_width).flex().justify_center().py(px(12.)).child(
                            div()
                                .w(page_width)
                                .h(page_height)
                                .flex()
                                .items_center()
                                .justify_center()
                                .relative()
                                .bg(gpui::white())
                                .shadow(vec![BoxShadow {
                                    color: hsla(0., 0., 0., 0.1),
                                    offset: point(px(0.), px(2.)),
                                    blur_radius: px(8.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                                .map(|d| match image {
                                    Some(image) => d.child(img(image).size_full().object_fit(ObjectFit::Contain)),
                                    None => {
                                        d.child(div().text_size(px(12.)).text_color(p.text_subtle).child(if failed {
                                            format!("Page {} could not be shown", index + 1)
                                        } else {
                                            format!("Loading page {}…", index + 1)
                                        }))
                                    }
                                })
                                .when_some(focus, |d, f| d.child(focus_overlay(&f, page_width, page_height, &p))),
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
            .flex_1()
            .min_w_0()
            .bg(p.track)
            .child(
                Self::pane_header(p)
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("PDF"))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(p.text_subtle)
                            .child(format!("Page {current} of {page_count}")),
                    )
                    .child(zoom_button("zoom-out", "−", -0.1))
                    .child(
                        div()
                            .w(px(40.))
                            .text_center()
                            .text_size(px(12.))
                            .text_color(p.text_secondary)
                            .child(zoom_label),
                    )
                    .child(zoom_button("zoom-in", "+", 0.1)),
            )
            .child(list)
    }

    fn render_markdown_pane(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let converting = self.is_converting();
        let has_text = self.markdown_path.is_some();
        let mode_index = if self.markdown_mode == MarkdownMode::Source { 0 } else { 1 };
        let this = cx.entity();

        let status = if converting {
            Some(("Converting…".to_string(), p.text_muted))
        } else if self.markdown_dirty {
            Some(("Unsaved changes · Ctrl+S".to_string(), p.warning))
        } else if has_text {
            Some(("✓ Saved".to_string(), p.success))
        } else {
            None
        };

        let body = if !has_text && !converting {
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_color(p.text_subtle)
                .child("Convert the PDF to see its Markdown here.")
                .into_any_element()
        } else if converting && !self.live_preview.is_empty() {
            div()
                .id("live-preview")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(24.))
                .child(TextView::markdown("markdown-live", self.live_preview.clone()))
                .into_any_element()
        } else if converting && !has_text {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(11.))
                .p(px(24.))
                .child(div().w(px(260.)).h(px(10.)).rounded(px(3.)).bg(p.accent_soft))
                .child(div().w(px(340.)).h(px(10.)).rounded(px(3.)).bg(p.placeholder))
                .child(div().w(px(300.)).h(px(10.)).rounded(px(3.)).bg(p.placeholder))
                .into_any_element()
        } else if self.markdown_mode == MarkdownMode::Preview {
            div()
                .id("preview")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(24.))
                .child(TextView::markdown("markdown-preview", self.preview_text.clone()).selectable(true))
                .into_any_element()
        } else {
            div().flex_1().min_h_0().child(Editor::new(&self.editor).bordered(false).h(relative(1.))).into_any_element()
        };

        let can_act = has_text && !converting;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .bg(p.surface)
            .child(
                Self::pane_header(p)
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Markdown"))
                    .child(div().w(px(150.)).child(ui::segmented(
                        "md-mode",
                        &["Source", "Preview"],
                        mode_index,
                        has_text,
                        p,
                        move |i, _, cx| {
                            let mode = if i == 0 { MarkdownMode::Source } else { MarkdownMode::Preview };
                            this.update(cx, |this, cx| this.set_markdown_mode(mode, cx))
                        },
                    )))
                    .child(div().flex_1())
                    .when_some(status, |d, (text, color)| {
                        d.child(div().text_size(px(12.)).text_color(color).child(text))
                    })
                    .child(ui::disabled(
                        ui::button("copy", "Copy", ButtonStyle::Ghost, p)
                            .when(can_act, |b| b.on_click(cx.listener(|this, _, _, cx| this.copy_markdown(cx)))),
                        !can_act,
                    ))
                    .child(ui::disabled(
                        ui::button("reveal", "Show in folder", ButtonStyle::Ghost, p)
                            .when(can_act, |b| b.on_click(cx.listener(|this, _, _, cx| this.reveal_markdown(cx)))),
                        !can_act,
                    )),
            )
            .child(body)
    }

    fn render_log(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let warnings = self.warning_count();
        let visible = self.log_visible;
        let hover = p.hover;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h(px(if visible { 128. } else { 34. }))
            .px(px(16.))
            .bg(p.log_bg)
            .border_t_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(34.))
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Log"))
                    .when(warnings > 0, |d| {
                        d.child(
                            div()
                                .px(px(6.))
                                .rounded(px(8.))
                                .bg(p.warning_soft)
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.warning)
                                .child(format!("{warnings} warning{}", if warnings == 1 { "" } else { "s" })),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("log-toggle")
                            .px(px(6.))
                            .rounded(px(4.))
                            .text_size(px(12.))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.log_visible = !this.log_visible;
                                cx.notify();
                            }))
                            .child(if visible { "Hide" } else { "Show" }),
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
                        .pb(px(8.))
                        .overflow_y_scroll()
                        .font_family(ui::mono())
                        .text_size(px(11.))
                        .line_height(px(18.))
                        .children(self.log.iter().rev().take(60).collect::<Vec<_>>().into_iter().rev().map(|e| {
                            let (tag, color) = match e.level {
                                LogLevel::Info => ("INFO ", p.text_muted),
                                LogLevel::Warning => ("WARN ", p.warning),
                                LogLevel::Error => ("ERROR", p.danger),
                            };
                            div()
                                .flex()
                                .gap(px(16.))
                                .text_color(color)
                                .child(div().flex_none().child(e.time.clone()))
                                .child(div().flex_none().child(tag))
                                .child(div().min_w_0().child(e.message.clone()))
                        })),
                )
            })
    }

    // ----- Status bar ----------------------------------------------------------

    fn render_status_bar(&self, p: &Palette) -> impl IntoElement {
        let (dot, message): (Hsla, String) = match &self.conversion {
            Conversion::Running { done, total, started, .. } => {
                let eta = if *done > 0 && total > done {
                    let per_page = started.elapsed().as_secs_f32() / *done as f32;
                    format!(" · about {} s left", (per_page * (*total - *done) as f32).ceil() as u32)
                } else {
                    String::new()
                };
                (p.accent, format!("Converting page {} of {}{eta}", (*done + 1).min((*total).max(1)), total))
            }
            Conversion::Done { elapsed, output } => {
                let pages = self.document.as_ref().map(|d| d.info.page_count).unwrap_or(0);
                let images = if output.image_count > 0 {
                    format!(" and {} image{}", output.image_count, if output.image_count == 1 { "" } else { "s" })
                } else {
                    String::new()
                };
                (
                    p.success,
                    format!(
                        "Converted {pages} pages in {:.1} s — saved {}{images}",
                        elapsed.as_secs_f32(),
                        display_name(&output.markdown_path)
                    ),
                )
            }
            Conversion::Failed(message) => (p.danger, format!("Conversion failed: {message}")),
            Conversion::Idle if self.document.is_some() => (p.text_faint, "Ready to convert".into()),
            Conversion::Idle => (p.text_faint, "Ready".into()),
        };

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(28.))
            .px(px(14.))
            .bg(p.chrome)
            .border_t_1()
            .border_color(p.border)
            .text_size(px(12.))
            .child(div().size(px(8.)).rounded_full().bg(dot))
            .child(div().flex_1().truncate().text_color(p.text_secondary).child(message))
            .child(div().text_color(p.text_subtle).child(self.models.status_label()))
    }
}
