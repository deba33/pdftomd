#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod dialog;
mod models;
mod store;
mod theme;
mod ui;
mod views;

use gpui_kit::*;

use crate::app::Workspace;
use crate::store::Store;
use crate::theme::Appearance;

fn main() {
    let store = Store::load();
    let initial_file = std::env::args_os().nth(1).map(std::path::PathBuf::from);

    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        app::bind_keys(cx);

        let appearance = match store.theme.as_deref() {
            Some("dark") => Appearance::Dark,
            Some("light") => Appearance::Light,
            _ => match cx.window_appearance() {
                WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
                _ => Appearance::Light,
            },
        };
        theme::apply(appearance, None, cx);

        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("PDF2MD".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            window_min_size: Some(size(px(960.), px(600.))),
            ..Default::default()
        };

        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut workspace = Workspace::new(appearance, store, window, cx);
                window.focus(&workspace.focus, cx);
                if let Some(path) = initial_file {
                    workspace.load_document(path, window, cx);
                }
                workspace
            })
        })
        .detach_and_log_err(cx);
    });
}
