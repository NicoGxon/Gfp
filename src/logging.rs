use std::backtrace::Backtrace;
use std::io::IsTerminal;
use std::panic;
use std::sync::{Arc, Once};

use gfp_config::{DirectorioApp, NivelLog, RegistroConfig};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder as RollingBuilder, InitError, RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::time::ChronoLocal;
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::reload;

const ENV_GFP_LOG: &str = "GFP_LOG";
const ENV_RUST_LOG: &str = "RUST_LOG";
const FORMATO_FECHA_ARCHIVO: &str = "%Y-%m-%dT%H:%M:%S%.3f%:z";
const FORMATO_HORA_CONSOLA: &str = "%H:%M:%S%.3f";

static HOOK_PANICOS: Once = Once::new();

/// Callback seguro entre hilos para actualizar el nivel de registro en caliente.
pub type RecargadorNivel = Arc<dyn Fn(NivelLog) + Send + Sync>;

/// Mantiene activo el hilo escritor de archivos y expone el control de recarga del nivel.
///
/// Debe conservarse vivo durante toda la ejecución de `main()` para asegurar
/// el vaciado del búfer al cerrar la aplicación.
pub struct GuardiaRegistro {
    _guardia_archivo: Option<WorkerGuard>,
    recargador: RecargadorNivel,
}

impl GuardiaRegistro {
    pub fn recargador(&self) -> RecargadorNivel {
        Arc::clone(&self.recargador)
    }
}

/// Inicializa el suscriptor global de `tracing`, la rotación diaria en archivo,
/// el puente de `log`, la limpieza por retención y el hook de pánicos.
pub fn inicializar(directorio: &DirectorioApp, config: &RegistroConfig) -> GuardiaRegistro {
    let env_gfp = std::env::var(ENV_GFP_LOG).ok();
    let env_rust = std::env::var(ENV_RUST_LOG).ok();
    let (filtro, origen_filtro, aviso_filtro) =
        construir_filtro(config.nivel, env_gfp.as_deref(), env_rust.as_deref());

    let (capa_archivo, guardia_archivo, aviso_archivo) =
        inicializar_capa_archivo(directorio, config.archivo_habilitado);

    let capa_consola = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .with_target(true)
        .with_timer(ChronoLocal::new(FORMATO_HORA_CONSOLA.to_owned()))
        .compact();

    let (filtro_recargable, handle) = reload::Layer::new(filtro);

    let _ = tracing_subscriber::registry()
        .with(filtro_recargable)
        .with(capa_consola)
        .with(capa_archivo)
        .try_init();

    instalar_hook_panicos();

    if let Some(aviso) = aviso_filtro {
        tracing::warn!("{aviso}");
    }
    if let Some(aviso) = aviso_archivo {
        tracing::warn!("{aviso}");
    }

    let archivo_activo = guardia_archivo.is_some();
    let carpeta_logs = archivo_activo.then(|| directorio.carpeta_logs());
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        modo_desarrollo = DirectorioApp::es_desarrollo(),
        directorio_datos = %directorio.raiz().display(),
        carpeta_logs = carpeta_logs
            .as_ref()
            .map(|ruta| tracing::field::display(ruta.display())),
        nivel = config.nivel.directiva(),
        origen_filtro,
        archivo_habilitado = archivo_activo,
        dias_retencion = config.dias_retencion.valor(),
        "Sistema de registro inicializado"
    );

    if archivo_activo {
        match directorio.limpiar_logs_antiguos(config.dias_retencion) {
            Ok(eliminados) if eliminados > 0 => {
                tracing::info!(
                    eliminados,
                    dias_retencion = config.dias_retencion.valor(),
                    "Se eliminaron archivos de registro antiguos"
                );
            }
            Ok(_) => {}
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    carpeta = %directorio.carpeta_logs().display(),
                    "No se pudieron limpiar los archivos de registro antiguos"
                );
            }
        }
    }

    let recargador: RecargadorNivel = Arc::new(move |nuevo_nivel| {
        let directiva = directivas_por_defecto(nuevo_nivel);
        match EnvFilter::try_new(&directiva) {
            Ok(nuevo_filtro) => {
                let oculta_info = matches!(
                    nuevo_nivel,
                    NivelLog::Off | NivelLog::Error | NivelLog::Warn
                );
                if oculta_info {
                    tracing::info!(
                        nivel = nuevo_nivel.directiva(),
                        "Reduciendo nivel de registro en caliente"
                    );
                }
                if let Err(err) = handle.reload(nuevo_filtro) {
                    tracing::warn!(
                        error = %err,
                        nivel = nuevo_nivel.directiva(),
                        "No se pudo actualizar el nivel de registro en caliente"
                    );
                } else if !oculta_info {
                    tracing::debug!(
                        nivel = nuevo_nivel.directiva(),
                        "Filtro de registro recargado"
                    );
                }
            }
            Err(err) => {
                tracing::warn!(
                    directiva = %directiva,
                    error = %err,
                    "Directiva de filtro de registro inválida"
                );
            }
        }
    });

    GuardiaRegistro {
        _guardia_archivo: guardia_archivo,
        recargador,
    }
}

fn inicializar_capa_archivo<S>(
    directorio: &DirectorioApp,
    habilitado: bool,
) -> (
    Option<impl tracing_subscriber::Layer<S>>,
    Option<WorkerGuard>,
    Option<String>,
)
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
{
    if !habilitado {
        return (None, None, None);
    }

    match crear_appender_archivo(directorio) {
        Ok(appender) => {
            let (escritor, guardia) = tracing_appender::non_blocking(appender);
            let capa = tracing_subscriber::fmt::layer()
                .with_writer(escritor)
                .with_ansi(false)
                .with_target(true)
                .with_timer(ChronoLocal::new(FORMATO_FECHA_ARCHIVO.to_owned()));
            (Some(capa), Some(guardia), None)
        }
        Err(err) => (
            None,
            None,
            Some(format!(
                "No se pudo inicializar el archivo de registro en '{}': {err}",
                directorio.carpeta_logs().display()
            )),
        ),
    }
}

fn crear_appender_archivo(directorio: &DirectorioApp) -> Result<RollingFileAppender, InitError> {
    RollingBuilder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix(DirectorioApp::prefijo_archivo_log())
        .build(directorio.carpeta_logs())
}

/// Construye las directivas de `EnvFilter` para los crates de GFP,
/// manteniendo las dependencias gráficas y de terceros en `warn` (o `error` / `off`).
pub fn directivas_por_defecto(nivel: NivelLog) -> String {
    let base = match nivel {
        NivelLog::Off => return "off".to_owned(),
        NivelLog::Error => "error",
        NivelLog::Warn | NivelLog::Info | NivelLog::Debug | NivelLog::Trace => "warn",
    };
    let d = nivel.directiva();
    format!("{base},gfp={d},gfp_ui={d},gfp_db={d},gfp_config={d},gfp_dominio={d}")
}

fn construir_filtro(
    nivel: NivelLog,
    env_gfp: Option<&str>,
    env_rust: Option<&str>,
) -> (EnvFilter, &'static str, Option<String>) {
    let por_defecto = directivas_por_defecto(nivel);

    let candidato = env_gfp
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|valor| (ENV_GFP_LOG, valor))
        .or_else(|| {
            env_rust
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|valor| (ENV_RUST_LOG, valor))
        });

    if let Some((variable, directiva)) = candidato {
        match EnvFilter::try_new(directiva) {
            Ok(filtro) => return (filtro, variable, None),
            Err(err) => {
                let aviso = format!(
                    "Variable {variable}='{directiva}' inválida ({err}); se usará la configuración de GFP."
                );
                let respaldo = EnvFilter::try_new(&por_defecto)
                    .unwrap_or_else(|_| EnvFilter::new("warn,gfp=info"));
                return (respaldo, "config.toml", Some(aviso));
            }
        }
    }

    let filtro =
        EnvFilter::try_new(&por_defecto).unwrap_or_else(|_| EnvFilter::new("warn,gfp=info"));
    (filtro, "config.toml", None)
}

fn instalar_hook_panicos() {
    HOOK_PANICOS.call_once(|| {
        let hook_anterior = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let mensaje = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("<payload no textual>");

            let ubicacion = info
                .location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "<desconocida>".to_owned());

            let hilo = std::thread::current()
                .name()
                .unwrap_or("sin-nombre")
                .to_owned();

            let backtrace = Backtrace::force_capture();

            tracing::error!(
                hilo = %hilo,
                ubicacion = %ubicacion,
                mensaje = %mensaje,
                backtrace = %backtrace,
                "Pánico no controlado en GFP"
            );

            hook_anterior(info);
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directivas_por_defecto_controlan_crates_de_gfp_y_terceros() {
        assert_eq!(directivas_por_defecto(NivelLog::Off), "off");
        assert_eq!(
            directivas_por_defecto(NivelLog::Error),
            "error,gfp=error,gfp_ui=error,gfp_db=error,gfp_config=error,gfp_dominio=error"
        );
        assert_eq!(
            directivas_por_defecto(NivelLog::Info),
            "warn,gfp=info,gfp_ui=info,gfp_db=info,gfp_config=info,gfp_dominio=info"
        );
        assert_eq!(
            directivas_por_defecto(NivelLog::Debug),
            "warn,gfp=debug,gfp_ui=debug,gfp_db=debug,gfp_config=debug,gfp_dominio=debug"
        );
    }

    #[test]
    fn construir_filtro_respeta_prioridad_gfp_log_rust_log_y_config() {
        let (_, origen, aviso) = construir_filtro(NivelLog::Info, Some("gfp=debug"), Some("error"));
        assert_eq!(origen, ENV_GFP_LOG);
        assert!(aviso.is_none());

        let (_, origen, aviso) = construir_filtro(NivelLog::Info, Some("   "), Some("gfp=trace"));
        assert_eq!(origen, ENV_RUST_LOG);
        assert!(aviso.is_none());

        let (_, origen, aviso) = construir_filtro(NivelLog::Warn, None, None);
        assert_eq!(origen, "config.toml");
        assert!(aviso.is_none());
    }

    #[test]
    fn construir_filtro_degrada_con_aviso_si_variable_entorno_es_invalida() {
        let (_, origen, aviso) =
            construir_filtro(NivelLog::Info, Some("gfp[=invalido"), Some("debug"));
        assert_eq!(origen, "config.toml");
        assert!(
            aviso
                .as_deref()
                .is_some_and(|msg| msg.contains(ENV_GFP_LOG))
        );
    }

    #[test]
    fn todas_las_directivas_por_defecto_son_filtros_validos() {
        for nivel in NivelLog::TODOS {
            let directiva = directivas_por_defecto(nivel);
            assert!(
                EnvFilter::try_new(&directiva).is_ok(),
                "Directiva inválida para {nivel:?}: {directiva}"
            );
        }
    }

    #[test]
    fn appender_diario_genera_archivo_reconocido_por_directorio_app() {
        use std::io::Write;

        let ruta = std::env::temp_dir().join(format!("gfp_log_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ruta);
        let dir = DirectorioApp::desde_raiz(ruta.clone()).expect("Debe crear directorio temporal");

        let mut appender = crear_appender_archivo(&dir).expect("Debe crear appender diario");
        writeln!(appender, "linea de prueba").expect("Debe escribir en el log");
        appender.flush().expect("Debe vaciar el buffer");
        drop(appender);

        let logs = dir.listar_logs().expect("Debe listar logs");
        assert_eq!(logs.len(), 1);
        let contenido = std::fs::read_to_string(&logs[0]).expect("Debe leer el log generado");
        assert!(contenido.contains("linea de prueba"));

        let _ = std::fs::remove_dir_all(&ruta);
    }
}
