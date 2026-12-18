mod logging;

use gfp_config::{Configuracion, DirectorioApp};

fn main() {
    let directorio = match DirectorioApp::inicializar() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!(
                "Error al inicializar el directorio de la aplicación: {}",
                err
            );
            std::process::exit(1);
        }
    };

    let (config, creada_por_defecto, error_config) =
        match Configuracion::cargar_con_estado(&directorio) {
            Ok((cfg, creada)) => (cfg, creada, None),
            Err(err) => (Configuracion::default(), false, Some(err)),
        };

    let guardia_logs = logging::inicializar(&directorio, &config.registro);

    if let Some(err) = error_config {
        tracing::warn!(
            ruta = %directorio.archivo_config().display(),
            error = %err,
            "No se pudo cargar config.toml; se usarán valores por defecto"
        );
    } else if creada_por_defecto {
        tracing::info!(
            ruta = %directorio.archivo_config().display(),
            "Archivo config.toml creado con valores por defecto"
        );
    } else {
        tracing::debug!(
            ruta = %directorio.archivo_config().display(),
            "Configuración cargada desde disco"
        );
    }

    let ruta_db_cli = std::env::args().nth(1);

    gfp_ui::ejecutar(
        directorio,
        config,
        ruta_db_cli,
        Some(guardia_logs.recargador()),
    );
}
