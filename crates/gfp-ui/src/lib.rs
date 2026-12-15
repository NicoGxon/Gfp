extern crate gpui_kit as gpui;

mod apariencia;
mod app;
mod components;
mod format;
mod store;
mod views;

use gfp_config::{Configuracion, DirectorioApp, TamanoFuente};
use gpui_kit::component::TitleBar;
use gpui_kit::*;

use crate::app::GfpApp;
use crate::components::escala::limite_en_viewport;
use crate::store::AppStore;

/// Inicia la interfaz gráfica de GFP resolviendo la base de datos según prioridad:
/// 1. Argumento CLI explícito (si se proporciona).
/// 2. `base_datos_activa` en `config.toml` (solo si el archivo aún existe).
/// 3. Base de datos predeterminada (`databases/principal.db`).
pub fn ejecutar(directorio: DirectorioApp, ruta_db_cli: Option<String>) {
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

    let ruta_db = resolver_ruta_inicio(&directorio, &config, ruta_db_cli);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            apariencia::inicializar(&directorio, &config.apariencia, cx);

            let tamano_ventana = tamano_ventana_inicial(
                config.apariencia.tamano_fuente,
                cx.primary_display().map(|d| d.visible_bounds().size),
            );
            let store_inicial = match AppStore::abrir(directorio, config, &ruta_db) {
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
                    tamano_ventana,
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

/// Escala la ventana inicial con la fuente configurada (70×45 rem), manteniendo
/// un mínimo cómodo sin superar nunca el área visible de la pantalla.
fn tamano_ventana_inicial(
    fuente: TamanoFuente,
    pantalla_visible: Option<Size<Pixels>>,
) -> Size<Pixels> {
    let rem = px(fuente.pixeles());
    let mut ancho = rems(70.).to_pixels(rem).max(px(840.));
    let mut alto = rems(45.).to_pixels(rem).max(px(560.));

    if let Some(pantalla) = pantalla_visible {
        ancho = ancho.min(limite_en_viewport(pantalla.width, 0.92, px(640.)));
        alto = alto.min(limite_en_viewport(pantalla.height, 0.90, px(480.)));
    }

    size(ancho, alto)
}

fn resolver_ruta_inicio(
    directorio: &DirectorioApp,
    config: &Configuracion,
    ruta_db_cli: Option<String>,
) -> String {
    if let Some(cli) = ruta_db_cli {
        return cli;
    }

    if let Some(guardada) = config.base_datos_activa.as_deref() {
        if let Some(ruta) = directorio.resolver_base_datos_activa(Some(guardada)) {
            return ruta.to_string_lossy().into_owned();
        }
        eprintln!(
            "Advertencia: la base de datos configurada '{}' no existe; se abrirá la predeterminada.",
            guardada
        );
    }

    directorio.db_por_defecto().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::{resolver_ruta_inicio, tamano_ventana_inicial};
    use gfp_config::{Configuracion, DirectorioApp, TamanoFuente};
    use gpui_kit::{px, size};
    use std::{env, fs};

    fn dir_temporal(nombre: &str) -> DirectorioApp {
        let mut ruta = env::temp_dir();
        ruta.push(format!("gfp_ui_inicio_{nombre}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&ruta);
        DirectorioApp::desde_raiz(ruta).expect("Debe crear directorio temporal")
    }

    #[test]
    fn resolver_ruta_inicio_respeta_prioridad_cli_config_y_defecto() {
        let dir = dir_temporal("prioridad");
        let negocio = dir.carpeta_databases().join("negocio.db");
        fs::write(&negocio, b"").unwrap();

        let mut cfg = Configuracion {
            base_datos_activa: Some("negocio.db".into()),
            ..Default::default()
        };

        // 1. CLI tiene prioridad sobre config.toml.
        assert_eq!(
            resolver_ruta_inicio(&dir, &cfg, Some("/tmp/manual.db".into())),
            "/tmp/manual.db"
        );

        // 2. Sin CLI, usa base_datos_activa si existe.
        assert_eq!(
            resolver_ruta_inicio(&dir, &cfg, None),
            negocio.to_string_lossy()
        );

        // 3. Si base_datos_activa fue borrada, vuelve a principal.db.
        cfg.base_datos_activa = Some("inexistente.db".into());
        assert_eq!(
            resolver_ruta_inicio(&dir, &cfg, None),
            dir.db_por_defecto().to_string_lossy()
        );

        let _ = fs::remove_dir_all(dir.raiz());
    }

    #[test]
    fn tamano_ventana_inicial_escala_con_la_fuente_y_respeta_pantalla() {
        assert_eq!(
            tamano_ventana_inicial(TamanoFuente::nuevo(16), None),
            size(px(1120.), px(720.))
        );
        assert_eq!(
            tamano_ventana_inicial(TamanoFuente::nuevo(10), None),
            size(px(840.), px(560.))
        );
        let acotada = tamano_ventana_inicial(
            TamanoFuente::nuevo(28),
            Some(size(px(1366.), px(768.))),
        );
        assert!(acotada.width <= px(1366. * 0.92 + 0.01));
        assert!(acotada.height <= px(768. * 0.90 + 0.01));

        let diminuta = tamano_ventana_inicial(
            TamanoFuente::nuevo(16),
            Some(size(px(600.), px(400.))),
        );
        assert!(diminuta.width <= px(600.));
        assert!(diminuta.height <= px(400.));
    }
}
