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

    let (config, error_config) = match Configuracion::cargar(&directorio) {
        Ok(cfg) => (cfg, None),
        Err(err) => (Configuracion::default(), Some(err)),
    };

    let guardia_logs = logging::inicializar(&directorio, &config.registro);

    if let Some(err) = error_config {
        tracing::warn!(
            ruta = %directorio.archivo_config().display(),
            error = %err,
            "No se pudo cargar config.toml; se usarán valores por defecto"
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
