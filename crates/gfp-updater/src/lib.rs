mod error;
mod instalacion;
mod manifiesto;
mod red;

use std::env;
use std::path::Path;
use std::time::Duration;

pub use error::ErrorActualizacion;
pub use instalacion::{ResultadoInstalacion, RutasEscritorio};
pub use manifiesto::{ActualizacionDisponible, PoliticaOrigen, ResultadoBusqueda};

use instalacion::{
    actualizar_recursos_escritorio, crear_staging_en, extraer_paquete_tar_gz,
    reemplazar_binario_atomico, verificar_binario_extraido, verificar_destino_actualizable,
};
use manifiesto::{
    TAMANO_MAXIMO_PAQUETE_BYTES, evaluar_manifiesto, validar_sha256, validar_tamano_paquete,
    validar_url_descarga, validar_url_manifiesto,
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

/// Consulta (en modo solo lectura) si existe una versión más reciente que `version_actual`.
pub fn buscar_actualizacion(version_actual: &str) -> Result<ResultadoBusqueda, ErrorActualizacion> {
    let url = url_manifiesto_efectiva();
    let politica = PoliticaOrigen::para_url_manifiesto(&url);
    buscar_actualizacion_desde(version_actual, &url, politica)
}

/// Variante parametrizable y de solo lectura de [`buscar_actualizacion`].
pub fn buscar_actualizacion_desde(
    version_actual: &str,
    url_manifiesto: &str,
    politica: PoliticaOrigen,
) -> Result<ResultadoBusqueda, ErrorActualizacion> {
    let target = target_actual().ok_or_else(|| {
        ErrorActualizacion::PlataformaNoSoportada(format!(
            "{}-{}",
            env::consts::OS,
            env::consts::ARCH
        ))
    })?;

    validar_url_manifiesto(url_manifiesto, politica)?;

    let solo_https = !politica.permite_http_local();
    let json = descargar_manifiesto(url_manifiesto, TIMEOUT_MANIFIESTO, solo_https)?;
    evaluar_manifiesto(&json, version_actual, target, politica)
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
    let politica = PoliticaOrigen::para_url_manifiesto(&url_manifiesto_efectiva());
    instalar_actualizacion_en(info, &destino, rutas_escritorio.as_ref(), politica)
}

/// Variante parametrizable de [`instalar_actualizacion`] que permite indicar el binario destino,
/// las rutas de escritorio y la política de origen (ideal para pruebas en directorios temporales).
pub fn instalar_actualizacion_en(
    info: &ActualizacionDisponible,
    destino_binario: &Path,
    rutas_escritorio: Option<&RutasEscritorio>,
    politica: PoliticaOrigen,
) -> Result<ResultadoInstalacion, ErrorActualizacion> {
    let tag = info.tag.trim();
    if tag.is_empty() {
        return Err(ErrorActualizacion::ManifiestoInvalido(
            "el campo 'tag' no puede estar vacío".into(),
        ));
    }

    validar_url_descarga(&info.url_descarga, Some(tag), politica)?;
    let sha256_esperado = validar_sha256(&info.sha256)?;
    if let Some(size) = info.tamano_bytes {
        validar_tamano_paquete(size)?;
    }

    let destino_canonico = verificar_destino_actualizable(destino_binario)?;
    let padre = destino_canonico
        .parent()
        .ok_or_else(|| ErrorActualizacion::SinPermisosEscritura(destino_canonico.clone()))?;

    let (carpeta_staging, _guardia_staging) = crear_staging_en(padre)?;
    let ruta_tarball = carpeta_staging.join("paquete.tar.gz");

    let max_bytes = info.tamano_bytes.unwrap_or(TAMANO_MAXIMO_PAQUETE_BYTES);
    let solo_https = !politica.permite_http_local();

    tracing::info!(
        version = %info.version,
        url = %info.url_descarga,
        "Descargando paquete de actualización"
    );

    let (sha256_obtenido, bytes) = descargar_archivo_con_sha256(
        &info.url_descarga,
        &ruta_tarball,
        max_bytes,
        TIMEOUT_DESCARGA,
        solo_https,
    )?;

    if sha256_obtenido != sha256_esperado {
        return Err(ErrorActualizacion::IntegridadInvalida {
            esperado: sha256_esperado,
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
