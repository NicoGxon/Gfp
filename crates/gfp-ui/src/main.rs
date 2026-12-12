extern crate gpui_kit as gpui;

mod app;
mod components;
mod format;
mod store;
mod views;

use gpui_kit::*;

use crate::app::GfpApp;
use crate::store::AppStore;

fn main() {
    let ruta_db = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "gfp.db".to_string());

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let store_inicial = match AppStore::abrir(&ruta_db) {
                Ok(store) => store,
                Err(err) => {
                    eprintln!("Error al abrir la base de datos '{}': {}", ruta_db, err);
                    cx.quit();
                    return;
                }
            };

            let store = cx.new(|_| store_inicial);

            let window_options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1120.), px(720.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("GFP - Gestor de Finanzas Personales".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            gpui_kit::open_window(window_options, cx, move |_, cx| {
                cx.new(|cx| GfpApp::new(store, cx))
            })
            .detach_and_log_err(cx);
        });
}
