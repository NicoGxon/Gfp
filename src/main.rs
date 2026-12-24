mod logging;

use gfp_config::{Configuracion, DirectorioApp};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, PartialEq, Eq)]
enum AccionCli {
    Ejecutar { ruta_db: Option<String> },
    MostrarVersion,
    MostrarAyuda,
}

fn parsear_argumentos<I, S>(args: I) -> Result<AccionCli, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut ruta_db: Option<String> = None;
    let mut solo_posicionales = false;

    for arg in args.into_iter().skip(1).map(Into::into) {
        if !solo_posicionales {
            match arg.as_str() {
                "-V" | "--version" => return Ok(AccionCli::MostrarVersion),
                "-h" | "--help" => return Ok(AccionCli::MostrarAyuda),
                "--" => {
                    solo_posicionales = true;
                    continue;
                }
                _ if arg.starts_with('-') => {
                    return Err(format!(
                        "Opción desconocida: '{arg}'. Usa --help para ver las opciones disponibles."
                    ));
                }
                _ => {}
            }
        }

        if ruta_db.is_some() {
            return Err(format!(
                "Argumento inesperado: '{arg}'. Solo se acepta una ruta de base de datos."
            ));
        }
        ruta_db = Some(arg);
    }

    Ok(AccionCli::Ejecutar { ruta_db })
}

fn texto_ayuda() -> String {
    format!(
        "\
GFP {VERSION} — Gestor de Finanzas Personales

Uso:
  gfp [opciones] [ruta_base_de_datos]

Opciones:
  -V, --version   Muestra la versión de GFP y sale
  -h, --help      Muestra esta ayuda y sale

Variables de entorno:
  GFP_DATA_DIR         Sobrescribe el directorio de datos de la aplicación
  GFP_LOG              Nivel o filtro de registro (por ejemplo: debug, info, warn)
  GFP_NO_UPDATE_CHECK  Desactiva la búsqueda automática de actualizaciones al iniciar"
    )
}

fn main() {
    let ruta_db_cli = match parsear_argumentos(std::env::args()) {
        Ok(AccionCli::MostrarVersion) => {
            println!("gfp {VERSION}");
            return;
        }
        Ok(AccionCli::MostrarAyuda) => {
            println!("{}", texto_ayuda());
            return;
        }
        Ok(AccionCli::Ejecutar { ruta_db }) => ruta_db,
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(2);
        }
    };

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

    gfp_ui::ejecutar(
        directorio,
        config,
        ruta_db_cli,
        Some(guardia_logs.recargador()),
    );
}

#[cfg(test)]
mod tests {
    use super::{AccionCli, parsear_argumentos};

    #[test]
    fn parsea_inicio_normal_y_ruta_de_base_de_datos() {
        assert_eq!(
            parsear_argumentos(["gfp"]).unwrap(),
            AccionCli::Ejecutar { ruta_db: None }
        );
        assert_eq!(
            parsear_argumentos(["gfp", "/tmp/personal.db"]).unwrap(),
            AccionCli::Ejecutar {
                ruta_db: Some("/tmp/personal.db".into())
            }
        );
        assert_eq!(
            parsear_argumentos(["gfp", "--", "-archivo.db"]).unwrap(),
            AccionCli::Ejecutar {
                ruta_db: Some("-archivo.db".into())
            }
        );
    }

    #[test]
    fn parsea_banderas_de_version_y_ayuda() {
        assert_eq!(
            parsear_argumentos(["gfp", "--version"]).unwrap(),
            AccionCli::MostrarVersion
        );
        assert_eq!(
            parsear_argumentos(["gfp", "-V"]).unwrap(),
            AccionCli::MostrarVersion
        );
        assert_eq!(
            parsear_argumentos(["gfp", "--help"]).unwrap(),
            AccionCli::MostrarAyuda
        );
        assert_eq!(
            parsear_argumentos(["gfp", "-h"]).unwrap(),
            AccionCli::MostrarAyuda
        );
    }

    #[test]
    fn rechaza_opciones_desconocidas_y_argumentos_extra() {
        assert!(parsear_argumentos(["gfp", "--desconocida"]).is_err());
        assert!(parsear_argumentos(["gfp", "a.db", "b.db"]).is_err());
    }
}
