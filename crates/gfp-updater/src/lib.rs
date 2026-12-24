mod error;
mod instalacion;
mod manifiesto;
mod red;

use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use error::ErrorActualizacion;
pub use instalacion::{ResultadoInstalacion, RutasEscritorio};
pub use manifiesto::{ActualizacionDisponible, ResultadoBusqueda};

use instalacion::{
    actualizar_recursos_escritorio, crear_staging_en, extraer_paquete_tar_gz,
    reemplazar_binario_atomico, verificar_binario_extraido, verificar_destino_actualizable,
};
use manifiesto::{
    TAMANO_MAXIMO_PAQUETE_BYTES, es_url_origen_local, evaluar_manifiesto, validar_url_descarga,
};
use red::{descargar_archivo_con_sha256, descargar_manifiesto};

/// URL pública por defecto del manifiesto generado por el workflow de Release.
pub const URL_MANIFIESTO_DEFECTO: &str =
    "https://github.com/NicoGxon/Gfp/releases/latest/download/latest.json";

/// Variable de entorno para desactivar por completo la comprobación automática.
pub const ENV_NO_UPDATE_CHECK: &str = "GFP_NO_UPDATE_CHECK";

/// Variable de entorno opcional para apuntar a un manifiesto alternativo (ej. pruebas locales).
pub const ENV_UPDATE_MANIFEST_URL: &str = "GFP_UPDATE_MANIFEST_URL";

const TIMEOUT_MANIFIESTO: Duration = Duration::from_secs(8);
const TIMEOUT_DESCARGA: Duration = Duration::from_secs(120);

/// Target triple soportado por el binario actual.
pub fn target_actual() -> Option<&'static str> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some("x86_64-unknown-linux-gnu")
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        None
    }
}

/// Indica si la búsqueda automática al iniciar está permitida en el entorno actual.
///
/// En compilaciones `debug` solo se habilita si se define explícitamente `GFP_UPDATE_MANIFEST_URL`,
/// evitando peticiones de red inesperadas durante el desarrollo y `cargo test`.
pub fn debe_buscar_al_inicio() -> bool {
    if variable_desactivacion_activa() {
        return false;
    }
    if cfg!(debug_assertions) {
        return url_manifiesto_personalizada().is_some();
    }
    target_actual().is_some()
}

/// Devuelve la URL efectiva del manifiesto (`GFP_UPDATE_MANIFEST_URL` o la oficial).
pub fn url_manifiesto_efectiva() -> String {
    url_manifiesto_personalizada().unwrap_or_else(|| URL_MANIFIESTO_DEFECTO.to_owned())
}

/// Consulta si existe una versión más reciente que `version_actual`.
pub fn buscar_actualizacion(version_actual: &str) -> Result<ResultadoBusqueda, ErrorActualizacion> {
    let url = url_manifiesto_efectiva();
    let ejecutable = env::current_exe().ok();
    buscar_actualizacion_desde(version_actual, &url, ejecutable.as_deref())
}

/// Variante parametrizable de [`buscar_actualizacion`] para pruebas y control explícito.
pub fn buscar_actualizacion_desde(
    version_actual: &str,
    url_manifiesto: &str,
    ruta_ejecutable: Option<&Path>,
) -> Result<ResultadoBusqueda, ErrorActualizacion> {
    let target = target_actual().ok_or_else(|| {
        ErrorActualizacion::PlataformaNoSoportada(format!(
            "{}-{}",
            env::consts::OS,
            env::consts::ARCH
        ))
    })?;

    let origen_local = es_url_origen_local(url_manifiesto);
    if !origen_local && !url_manifiesto.starts_with("https://") {
        return Err(ErrorActualizacion::UrlNoPermitida(
            url_manifiesto.to_owned(),
        ));
    }

    let json = descargar_manifiesto(url_manifiesto, TIMEOUT_MANIFIESTO)?;
    let resultado = evaluar_manifiesto(&json, version_actual, target, origen_local)?;

    if matches!(resultado, ResultadoBusqueda::Disponible(_))
        && let Some(ruta) = ruta_ejecutable
    {
        verificar_destino_actualizable(ruta)?;
    }

    Ok(resultado)
}

/// Descarga, verifica (SHA-256 + `--version`) e instala atómicamente la actualización sobre el
/// binario actual de GFP.
pub fn instalar_actualizacion(
    info: &ActualizacionDisponible,
) -> Result<ResultadoInstalacion, ErrorActualizacion> {
    let destino = env::current_exe().map_err(|err| {
        ErrorActualizacion::SistemaArchivos(format!(
            "no se pudo determinar la ruta del ejecutable actual: {err}"
        ))
    })?;
    let rutas_escritorio = RutasEscritorio::xdg_actual();
    instalar_actualizacion_en(info, &destino, rutas_escritorio.as_ref())
}

/// Variante parametrizable de [`instalar_actualizacion`] que permite indicar el binario destino
/// y las rutas de escritorio (ideal para pruebas en directorios temporales).
pub fn instalar_actualizacion_en(
    info: &ActualizacionDisponible,
    destino_binario: &Path,
    rutas_escritorio: Option<&RutasEscritorio>,
) -> Result<ResultadoInstalacion, ErrorActualizacion> {
    validar_url_descarga(&info.url_descarga, info.origen_local_permitido)?;

    let destino_canonico = verificar_destino_actualizable(destino_binario)?;
    let padre = destino_canonico.parent().ok_or_else(|| {
        ErrorActualizacion::SinPermisosEscritura(destino_canonico.clone())
    })?;

    let (carpeta_staging, _guardia_staging) = crear_staging_en(padre)?;
    let ruta_tarball = carpeta_staging.join("paquete.tar.gz");

    let max_bytes = info
        .tamano_bytes
        .map(|s| s.min(TAMANO_MAXIMO_PAQUETE_BYTES))
        .unwrap_or(TAMANO_MAXIMO_PAQUETE_BYTES);

    tracing::info!(
        version = %info.version,
        url = %info.url_descarga,
        "Descargando paquete de actualización"
    );

    let (sha256_obtenido, bytes) =
        descargar_archivo_con_sha256(&info.url_descarga, &ruta_tarball, max_bytes, TIMEOUT_DESCARGA)?;

    if sha256_obtenido != info.sha256 {
        return Err(ErrorActualizacion::IntegridadInvalida {
            esperado: info.sha256.clone(),
            obtenido: sha256_obtenido,
        });
    }

    tracing::debug!(bytes, sha256 = %sha256_obtenido, "Integridad SHA-256 verificada");

    let paquete = extraer_paquete_tar_gz(&ruta_tarball, &carpeta_staging)?;
    verificar_binario_extraido(&paquete.binario, &info.version)?;
    reemplazar_binario_atomico(&paquete.binario, &destino_canonico)?;

    let recursos_escritorio_actualizados = rutas_escritorio
        .map(|rutas| actualizar_recursos_escritorio(&paquete, &destino_canonico, rutas))
        .unwrap_or(false);

    tracing::info!(
        version = %info.version,
        destino = %destino_canonico.display(),
        recursos_escritorio_actualizados,
        "Actualización instalada correctamente"
    );

    Ok(ResultadoInstalacion {
        version_instalada: info.version.clone(),
        ruta_binario: destino_canonico,
        recursos_escritorio_actualizados,
    })
}

/// Resuelve la ruta canónica del ejecutable actual antes de cualquier reemplazo en disco.
pub fn ruta_ejecutable_actual() -> Option<PathBuf> {
    let ruta = env::current_exe().ok()?;
    Some(std::fs::canonicalize(&ruta).unwrap_or(ruta))
}

fn variable_desactivacion_activa() -> bool {
    env::var(ENV_NO_UPDATE_CHECK)
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

fn url_manifiesto_personalizada() -> Option<String> {
    env::var(ENV_UPDATE_MANIFEST_URL)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}
