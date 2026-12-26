extern crate gpui_kit as gpui;

mod actualizador;
mod apariencia;
mod app;
mod components;
mod format;
mod store;
#[cfg(test)]
pub(crate) mod test_support;
mod views;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use gfp_config::{Configuracion, DirectorioApp, NivelLog, TamanoFuente};
use gpui_kit::component::TitleBar;
use gpui_kit::*;

use crate::app::GfpApp;
use crate::components::escala::limite_en_viewport;
use crate::store::AppStore;

pub(crate) const VERSION_APP: &str = env!("CARGO_PKG_VERSION");

/// Callback opcional provisto por el binario para actualizar el nivel de registro en caliente.
pub type RecargadorNivelLog = Arc<dyn Fn(NivelLog) + Send + Sync>;

/// Inicia la interfaz gráfica de GFP resolviendo la base de datos según prioridad:
/// 1. Argumento CLI explícito (si se proporciona).
/// 2. `base_datos_activa` en `config.toml` (solo si el archivo aún existe).
/// 3. Base de datos predeterminada (`databases/principal.db`).
pub fn ejecutar(
    directorio: DirectorioApp,
    config: Configuracion,
    ruta_db_cli: Option<String>,
    recargador_log: Option<RecargadorNivelLog>,
) {
    let args_reinicio = construir_args_reinicio(ruta_db_cli.as_deref());
    let ruta_db = resolver_ruta_inicio(&directorio, &config, ruta_db_cli);
    tracing::info!(ruta_db = %ruta_db, "Iniciando interfaz gráfica de GFP");

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.set_app_identity("gfp", "GFP");

            apariencia::inicializar(&directorio, &config.apariencia, cx);

            let tamano_ventana = tamano_ventana_inicial(
                config.apariencia.tamano_fuente,
                cx.primary_display().map(|d| d.visible_bounds().size),
            );
            let store_inicial = match AppStore::abrir(directorio, config, &ruta_db) {
                Ok(store) => store.con_recargador_log(recargador_log),
                Err(err) => {
                    tracing::error!(
                        ruta_db = %ruta_db,
                        error = %err,
                        "No se pudo abrir la base de datos al iniciar; cerrando aplicación"
                    );
                    cx.quit();
                    return;
                }
            };

            let store = cx.new(|_| store_inicial);
            let titulo_inicial =
                crate::components::title_bar::titulo_ventana(&store.read(cx).nombre_db());

            tracing::debug!(
                ancho_px = f32::from(tamano_ventana.width),
                alto_px = f32::from(tamano_ventana.height),
                "Abriendo ventana principal de GFP"
            );

            let window_background =
                apariencia::apariencia_ventana(&store.read(cx).configuracion().apariencia);
            let window_options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    tamano_ventana,
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some(titulo_inicial.into()),
                    ..TitleBar::title_bar_options()
                }),
                window_background,
                app_id: Some("gfp".into()),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(window_options, cx, move |window, cx| {
                let id_principal = window.window_handle().window_id();
                cx.on_window_closed(move |cx, cerrada_id| {
                    if cerrada_id == id_principal {
                        cx.quit();
                    }
                })
                .detach();
                cx.new(|cx| GfpApp::new_con_args(store, args_reinicio, cx))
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

fn construir_args_reinicio(ruta_db_cli: Option<&str>) -> Vec<OsString> {
    let Some(ruta) = ruta_db_cli else {
        return Vec::new();
    };
    let path = PathBuf::from(ruta);
    let resuelta = if path.is_absolute() {
        path
    } else {
        std::fs::canonicalize(&path)
            .or_else(|_| std::env::current_dir().map(|cwd| cwd.join(&path)))
            .unwrap_or(path)
    };
    vec![OsString::from("--"), resuelta.into_os_string()]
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
        tracing::warn!(
            base_datos = %guardada,
            "La base de datos configurada no existe; se abrirá la predeterminada"
        );
    }

    directorio.db_por_defecto().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::{construir_args_reinicio, resolver_ruta_inicio, tamano_ventana_inicial};
    use gfp_config::{Configuracion, DirectorioApp, TamanoFuente};
    use gpui_kit::{px, size};
    use std::ffi::OsString;
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    #[test]
    fn construir_args_reinicio_omite_vacio_y_resuelve_rutas_con_separador() {
        assert!(construir_args_reinicio(None).is_empty());

        let absoluta = construir_args_reinicio(Some("/tmp/-especial.db"));
        assert_eq!(
            absoluta,
            vec![OsString::from("--"), OsString::from("/tmp/-especial.db")]
        );

        let relativa = construir_args_reinicio(Some("local.db"));
        assert_eq!(relativa.len(), 2);
        assert_eq!(relativa[0], OsString::from("--"));
        assert!(Path::new(&relativa[1]).is_absolute());
        assert!(Path::new(&relativa[1]).ends_with("local.db"));
    }

    #[test]
    fn resolver_ruta_inicio_respeta_prioridad_cli_config_y_defecto() {
        let tmp = tempdir().expect("Debe crear directorio temporal");
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf())
            .expect("Debe inicializar directorio de aplicación");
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
