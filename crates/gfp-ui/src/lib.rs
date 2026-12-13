extern crate gpui_kit as gpui;

mod apariencia;
mod app;
mod components;
mod format;
mod store;
mod views;

use gfp_config::{Configuracion, DirectorioApp};
use gpui_kit::component::TitleBar;
use gpui_kit::*;

use crate::apariencia::{
    aplicar_apariencia, cargar_catalogo_temas, registrar_fuentes_embebidas,
    registrar_fuentes_usuario,
};
use crate::app::GfpApp;
use crate::store::AppStore;

/// Inicia la interfaz gráfica de GFP usando el directorio centralizado y la base de datos indicada.
pub fn ejecutar(directorio: DirectorioApp, ruta_db: String) {
    let config = match Configuracion::cargar(&directorio) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!(
                "Advertencia: no se pudo cargar config.toml, se usarán valores por defecto: {}",
                err
            );
            Configuracion::default()
        }
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            registrar_fuentes_embebidas(cx);
            let fuentes_usuario = registrar_fuentes_usuario(&directorio, cx);
            let temas = cargar_catalogo_temas(&directorio, cx);
            aplicar_apariencia(&config.apariencia, &temas, cx);

            let store_inicial =
                match AppStore::abrir(directorio.clone(), config.clone(), fuentes_usuario, &ruta_db)
                {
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
                titlebar: Some(TitleBar::title_bar_options()),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(window_options, cx, move |_, cx| {
                cx.new(|cx| GfpApp::new(store, cx))
            })
            .detach_and_log_err(cx);
        });
}
