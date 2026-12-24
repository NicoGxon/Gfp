use std::collections::BTreeMap;

use semver::Version;
use serde::Deserialize;

use crate::error::ErrorActualizacion;

pub const ESQUEMA_SOPORTADO: u32 = 1;
pub const TAMANO_MAXIMO_PAQUETE_BYTES: u64 = 256 * 1024 * 1024;
const PREFIJO_OFICIAL_DESCARGA: &str = "https://github.com/NicoGxon/Gfp/releases/download/";

#[derive(Debug, Clone, Deserialize)]
pub struct ManifiestoRelease {
    pub schema_version: u32,
    pub version: String,
    pub tag: String,
    #[serde(default)]
    pub notes_url: Option<String>,
    pub platforms: BTreeMap<String, ArtefactoPlataforma>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArtefactoPlataforma {
    pub archive: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: Option<u64>,
}

/// Información validada de una versión más reciente lista para descargarse e instalarse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActualizacionDisponible {
    pub version: String,
    pub tag: String,
    pub url_descarga: String,
    pub sha256: String,
    pub tamano_bytes: Option<u64>,
    pub url_notas: Option<String>,
    pub origen_local_permitido: bool,
}

/// Resultado de consultar el manifiesto remoto frente a la versión actualmente en ejecución.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoBusqueda {
    Actualizado,
    Disponible(ActualizacionDisponible),
}

pub fn evaluar_manifiesto(
    json: &str,
    version_actual: &str,
    target: &str,
    origen_local_permitido: bool,
) -> Result<ResultadoBusqueda, ErrorActualizacion> {
    let manifiesto: ManifiestoRelease = serde_json::from_str(json)
        .map_err(|err| ErrorActualizacion::ManifiestoInvalido(err.to_string()))?;

    if manifiesto.schema_version != ESQUEMA_SOPORTADO {
        return Err(ErrorActualizacion::ManifiestoInvalido(format!(
            "schema_version {} no soportada (se esperaba {ESQUEMA_SOPORTADO})",
            manifiesto.schema_version
        )));
    }

    let actual = parsear_version(version_actual)?;
    let remota = parsear_version(&manifiesto.version)?;

    if remota <= actual {
        return Ok(ResultadoBusqueda::Actualizado);
    }

    let artefacto = manifiesto
        .platforms
        .get(target)
        .ok_or_else(|| ErrorActualizacion::PlataformaNoSoportada(target.to_owned()))?;

    let sha256 = validar_sha256(&artefacto.sha256)?;
    validar_url_descarga(&artefacto.url, origen_local_permitido)?;

    if let Some(size) = artefacto.size
        && (size == 0 || size > TAMANO_MAXIMO_PAQUETE_BYTES)
    {
        return Err(ErrorActualizacion::ManifiestoInvalido(format!(
            "tamaño de paquete fuera de rango ({size} bytes)"
        )));
    }

    if manifiesto.tag.trim().is_empty() {
        return Err(ErrorActualizacion::ManifiestoInvalido(
            "el campo 'tag' no puede estar vacío".into(),
        ));
    }

    if artefacto.archive.trim().is_empty() {
        return Err(ErrorActualizacion::ManifiestoInvalido(
            "el campo 'archive' no puede estar vacío".into(),
        ));
    }

    Ok(ResultadoBusqueda::Disponible(ActualizacionDisponible {
        version: remota.to_string(),
        tag: manifiesto.tag,
        url_descarga: artefacto.url.clone(),
        sha256,
        tamano_bytes: artefacto.size,
        url_notas: manifiesto.notes_url,
        origen_local_permitido,
    }))
}

pub fn es_url_origen_local(url: &str) -> bool {
    let limpia = url.trim();
    limpia.starts_with("http://127.0.0.1:")
        || limpia.starts_with("http://127.0.0.1/")
        || limpia.starts_with("http://localhost:")
        || limpia.starts_with("http://localhost/")
        || limpia.starts_with("http://[::1]:")
}

pub fn validar_url_descarga(url: &str, origen_local_permitido: bool) -> Result<(), ErrorActualizacion> {
    let limpia = url.trim();
    if limpia.starts_with(PREFIJO_OFICIAL_DESCARGA) {
        return Ok(());
    }
    if origen_local_permitido && es_url_origen_local(limpia) {
        return Ok(());
    }
    Err(ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))
}

fn parsear_version(raw: &str) -> Result<Version, ErrorActualizacion> {
    let limpia = raw.trim().trim_start_matches('v');
    Version::parse(limpia).map_err(|err| {
        ErrorActualizacion::ManifiestoInvalido(format!("versión semver inválida '{raw}': {err}"))
    })
}

fn validar_sha256(raw: &str) -> Result<String, ErrorActualizacion> {
    let limpio = raw.trim();
    if limpio.len() != 64 || !limpio.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ErrorActualizacion::ManifiestoInvalido(format!(
            "hash SHA-256 inválido '{raw}'"
        )));
    }
    Ok(limpio.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: &str = "x86_64-unknown-linux-gnu";

    fn json_valido(schema: u32, version: &str, url: &str, sha256: &str) -> String {
        format!(
            r#"{{
              "schema_version": {schema},
              "version": "{version}",
              "tag": "v{version}",
              "notes_url": "https://github.com/NicoGxon/Gfp/releases/tag/v{version}",
              "platforms": {{
                "{TARGET}": {{
                  "archive": "gfp-{TARGET}.tar.gz",
                  "url": "{url}",
                  "sha256": "{sha256}",
                  "size": 1024
                }}
              }}
            }}"#
        )
    }

    #[test]
    fn acepta_manifiesto_oficial_y_normaliza_sha256_a_minusculas() {
        let sha_mayus = "ABCDEF0123456789".repeat(4);
        let url = "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp-x86_64-unknown-linux-gnu.tar.gz";
        let res = evaluar_manifiesto(&json_valido(1, "0.2.0", url, &sha_mayus), "0.1.1", TARGET, false)
            .unwrap();
        let ResultadoBusqueda::Disponible(info) = res else {
            panic!("esperaba actualización disponible");
        };
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.sha256, sha_mayus.to_ascii_lowercase());
    }

    #[test]
    fn rechaza_schema_no_soportado_plataforma_ausente_y_sha_invalido() {
        let sha = "a".repeat(64);
        let url = "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp.tar.gz";

        assert!(matches!(
            evaluar_manifiesto(&json_valido(2, "0.2.0", url, &sha), "0.1.1", TARGET, false),
            Err(ErrorActualizacion::ManifiestoInvalido(_))
        ));
        assert!(matches!(
            evaluar_manifiesto(&json_valido(1, "0.2.0", url, &sha), "0.1.1", "aarch64-unknown-linux-gnu", false),
            Err(ErrorActualizacion::PlataformaNoSoportada(_))
        ));
        assert!(matches!(
            evaluar_manifiesto(&json_valido(1, "0.2.0", url, "corto"), "0.1.1", TARGET, false),
            Err(ErrorActualizacion::ManifiestoInvalido(_))
        ));
    }
}
