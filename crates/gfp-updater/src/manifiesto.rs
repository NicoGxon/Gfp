use std::collections::BTreeMap;

use semver::Version;
use serde::Deserialize;
use ureq::http::Uri;

use crate::error::ErrorActualizacion;

pub const ESQUEMA_SOPORTADO: u32 = 1;
pub const TAMANO_MAXIMO_PAQUETE_BYTES: u64 = 256 * 1024 * 1024;
const HOST_OFICIAL: &str = "github.com";
const PREFIJO_RUTA_DESCARGA_OFICIAL: &str = "/NicoGxon/Gfp/releases/download/";
const PREFIJO_RUTA_RELEASES_OFICIAL: &str = "/NicoGxon/Gfp/releases/";

/// Política de orígenes aceptados para consultar manifiestos y descargar paquetes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PoliticaOrigen {
    /// Solo acepta HTTPS oficial (`github.com/NicoGxon/Gfp/releases/...`).
    #[default]
    SoloOficial,
    /// Además de orígenes oficiales, acepta HTTP en loopback (`127.0.0.1`, `localhost`, `[::1]`)
    /// para desarrollo y pruebas locales.
    PermitirLocal,
}

impl PoliticaOrigen {
    /// Deriva la política apropiada a partir de la URL de manifiesto configurada.
    pub fn para_url_manifiesto(url_manifiesto: &str) -> Self {
        if es_url_origen_local(url_manifiesto) {
            Self::PermitirLocal
        } else {
            Self::SoloOficial
        }
    }

    pub(crate) fn permite_http_local(self) -> bool {
        matches!(self, Self::PermitirLocal)
    }
}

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
    politica: PoliticaOrigen,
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

    let tag = manifiesto.tag.trim();
    if tag.is_empty() {
        return Err(ErrorActualizacion::ManifiestoInvalido(
            "el campo 'tag' no puede estar vacío".into(),
        ));
    }

    let artefacto = manifiesto
        .platforms
        .get(target)
        .ok_or_else(|| ErrorActualizacion::PlataformaNoSoportada(target.to_owned()))?;

    if artefacto.archive.trim().is_empty() {
        return Err(ErrorActualizacion::ManifiestoInvalido(
            "el campo 'archive' no puede estar vacío".into(),
        ));
    }

    let sha256 = validar_sha256(&artefacto.sha256)?;
    validar_url_descarga(&artefacto.url, Some(tag), politica)?;

    if let Some(size) = artefacto.size {
        validar_tamano_paquete(size)?;
    }

    let url_notas = match manifiesto.notes_url.as_deref().map(str::trim) {
        Some(url) if !url.is_empty() => {
            validar_url_notas(url, politica)?;
            Some(url.to_owned())
        }
        _ => None,
    };

    Ok(ResultadoBusqueda::Disponible(ActualizacionDisponible {
        version: remota.to_string(),
        tag: tag.to_owned(),
        url_descarga: artefacto.url.trim().to_owned(),
        sha256,
        tamano_bytes: artefacto.size,
        url_notas,
    }))
}

pub fn es_url_origen_local(url: &str) -> bool {
    let Some(uri) = parsear_uri_segura(url) else {
        return false;
    };
    uri.scheme_str() == Some("http") && es_host_loopback(&uri)
}

pub fn validar_url_manifiesto(
    url: &str,
    politica: PoliticaOrigen,
) -> Result<(), ErrorActualizacion> {
    let limpia = url.trim();
    let uri = parsear_uri_segura(limpia)
        .ok_or_else(|| ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))?;

    if politica.permite_http_local() && uri.scheme_str() == Some("http") && es_host_loopback(&uri) {
        return Ok(());
    }

    if uri.scheme_str() == Some("https") {
        return Ok(());
    }

    Err(ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))
}

pub fn validar_url_descarga(
    url: &str,
    tag_esperado: Option<&str>,
    politica: PoliticaOrigen,
) -> Result<(), ErrorActualizacion> {
    let limpia = url.trim();
    let uri = parsear_uri_segura(limpia)
        .ok_or_else(|| ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))?;

    if politica.permite_http_local() && uri.scheme_str() == Some("http") && es_host_loopback(&uri) {
        return Ok(());
    }

    if es_uri_github_oficial(&uri) {
        let ruta = uri.path();
        if let Some(resto) = ruta.strip_prefix(PREFIJO_RUTA_DESCARGA_OFICIAL)
            && !resto.is_empty()
        {
            if let Some(tag) = tag_esperado {
                let prefijo_tag = format!("{tag}/");
                if let Some(archivo) = resto.strip_prefix(&prefijo_tag)
                    && !archivo.is_empty()
                {
                    return Ok(());
                }
            } else {
                return Ok(());
            }
        }
    }

    Err(ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))
}

pub fn validar_url_notas(url: &str, politica: PoliticaOrigen) -> Result<(), ErrorActualizacion> {
    let limpia = url.trim();
    let uri = parsear_uri_segura(limpia)
        .ok_or_else(|| ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))?;

    if politica.permite_http_local() && uri.scheme_str() == Some("http") && es_host_loopback(&uri) {
        return Ok(());
    }

    if es_uri_github_oficial(&uri) && uri.path().starts_with(PREFIJO_RUTA_RELEASES_OFICIAL) {
        return Ok(());
    }

    Err(ErrorActualizacion::UrlNoPermitida(limpia.to_owned()))
}

pub fn validar_tamano_paquete(size: u64) -> Result<(), ErrorActualizacion> {
    if size == 0 || size > TAMANO_MAXIMO_PAQUETE_BYTES {
        return Err(ErrorActualizacion::ManifiestoInvalido(format!(
            "tamaño de paquete fuera de rango ({size} bytes)"
        )));
    }
    Ok(())
}

pub fn validar_sha256(raw: &str) -> Result<String, ErrorActualizacion> {
    let limpio = raw.trim();
    if limpio.len() != 64 || !limpio.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ErrorActualizacion::ManifiestoInvalido(format!(
            "hash SHA-256 inválido '{raw}'"
        )));
    }
    Ok(limpio.to_ascii_lowercase())
}

fn parsear_uri_segura(raw: &str) -> Option<Uri> {
    let limpia = raw.trim();
    if limpia.is_empty() || limpia.bytes().any(|b| b.is_ascii_control() || b == b' ') {
        return None;
    }
    let uri: Uri = limpia.parse().ok()?;
    let authority = uri.authority()?;
    // Rechazar userinfo (`user@host`) para evitar confusión de autoridad en URLs.
    if authority.as_str().contains('@') {
        return None;
    }
    let host = uri.host()?;
    if host.is_empty() {
        return None;
    }
    // `http::Uri` no valida el puerto hasta parsearlo: exigimos coincidencia exacta con `host` o `host:puerto`.
    let resto = authority.as_str().strip_prefix(host)?;
    if !resto.is_empty() {
        let puerto = resto.strip_prefix(':')?;
        if puerto.is_empty()
            || !puerto.bytes().all(|b| b.is_ascii_digit())
            || puerto.parse::<u16>().is_err()
        {
            return None;
        }
    }
    // Rechazar segmentos de traversal (`..`) en la ruta.
    if uri.path().split('/').any(|seg| seg == "..") {
        return None;
    }
    Some(uri)
}

fn es_host_loopback(uri: &Uri) -> bool {
    matches!(
        uri.host().map(str::to_ascii_lowercase).as_deref(),
        Some("127.0.0.1" | "localhost" | "[::1]")
    )
}

fn es_uri_github_oficial(uri: &Uri) -> bool {
    uri.scheme_str() == Some("https")
        && uri.port_u16().is_none()
        && uri
            .host()
            .is_some_and(|h| h.eq_ignore_ascii_case(HOST_OFICIAL))
}

fn parsear_version(raw: &str) -> Result<Version, ErrorActualizacion> {
    let limpia = raw.trim().trim_start_matches('v');
    Version::parse(limpia).map_err(|err| {
        ErrorActualizacion::ManifiestoInvalido(format!("versión semver inválida '{raw}': {err}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: &str = "x86_64-unknown-linux-gnu";

    fn json_valido(
        schema: u32,
        version: &str,
        url: &str,
        sha256: &str,
        notes_url: Option<&str>,
    ) -> String {
        let notes = match notes_url {
            Some(u) => format!(r#""notes_url": "{u}","#),
            None => String::new(),
        };
        format!(
            r#"{{
              "schema_version": {schema},
              "version": "{version}",
              "tag": "v{version}",
              {notes}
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
        let notes = "https://github.com/NicoGxon/Gfp/releases/tag/v0.2.0";
        let res = evaluar_manifiesto(
            &json_valido(1, "0.2.0", url, &sha_mayus, Some(notes)),
            "0.1.1",
            TARGET,
            PoliticaOrigen::SoloOficial,
        )
        .unwrap();
        let ResultadoBusqueda::Disponible(info) = res else {
            panic!("esperaba actualización disponible");
        };
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.sha256, sha_mayus.to_ascii_lowercase());
        assert_eq!(info.url_notas.as_deref(), Some(notes));
    }

    #[test]
    fn rechaza_schema_no_soportado_plataforma_ausente_y_sha_invalido() {
        let sha = "a".repeat(64);
        let url = "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp.tar.gz";

        assert!(matches!(
            evaluar_manifiesto(
                &json_valido(2, "0.2.0", url, &sha, None),
                "0.1.1",
                TARGET,
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::ManifiestoInvalido(_))
        ));
        assert!(matches!(
            evaluar_manifiesto(
                &json_valido(1, "0.2.0", url, &sha, None),
                "0.1.1",
                "aarch64-unknown-linux-gnu",
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::PlataformaNoSoportada(_))
        ));
        assert!(matches!(
            evaluar_manifiesto(
                &json_valido(1, "0.2.0", url, "corto", None),
                "0.1.1",
                TARGET,
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::ManifiestoInvalido(_))
        ));
    }

    #[test]
    fn rechaza_urls_con_userinfo_traversal_tag_inconsistente_o_notas_invalidas() {
        assert!(!es_url_origen_local("http://localhost:80@atacante.test/latest.json"));
        assert!(!es_url_origen_local("http://127.0.0.1:80.atacante.test/latest.json"));
        assert!(es_url_origen_local("http://127.0.0.1:8080/latest.json"));
        assert!(es_url_origen_local("http://[::1]:8080/latest.json"));

        assert!(matches!(
            validar_url_manifiesto(
                "https://github.com@atacante.test/latest.json",
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::UrlNoPermitida(_))
        ));
        assert!(matches!(
            validar_url_descarga(
                "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/../../otro/gfp.tar.gz",
                Some("v0.2.0"),
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::UrlNoPermitida(_))
        ));
        assert!(matches!(
            validar_url_descarga(
                "https://github.com/NicoGxon/Gfp/releases/download/v0.1.0/gfp.tar.gz",
                Some("v0.2.0"),
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::UrlNoPermitida(_))
        ));

        let sha = "a".repeat(64);
        let url = "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp.tar.gz";
        assert!(matches!(
            evaluar_manifiesto(
                &json_valido(1, "0.2.0", url, &sha, Some("javascript:alert(1)")),
                "0.1.1",
                TARGET,
                PoliticaOrigen::SoloOficial
            ),
            Err(ErrorActualizacion::UrlNoPermitida(_))
        ));
    }
}
