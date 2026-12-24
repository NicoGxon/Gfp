use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

use crate::error::ErrorActualizacion;

const TAMANO_MAXIMO_MANIFIESTO_BYTES: usize = 1024 * 1024;
const USER_AGENT: &str = concat!("gfp/", env!("CARGO_PKG_VERSION"));

pub fn crear_agente(timeout: Duration) -> Agent {
    // Reutiliza `ring`, ya presente en el workspace, evitando depender de `aws-lc-sys`/cmake.
    #[allow(deprecated)]
    let proveedor = Arc::new(rustls::crypto::ring::default_provider());
    Agent::config_builder()
        .timeout_global(Some(timeout))
        .user_agent(USER_AGENT)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .unversioned_rustls_crypto_provider(proveedor)
                .build(),
        )
        .build()
        .new_agent()
}

pub fn descargar_manifiesto(url: &str, timeout: Duration) -> Result<String, ErrorActualizacion> {
    let agente = crear_agente(timeout);
    let respuesta = agente
        .get(url)
        .header("Accept", "application/json")
        .call()
        .map_err(|err| ErrorActualizacion::Red(err.to_string()))?;

    let mut reader = respuesta
        .into_body()
        .into_reader()
        .take((TAMANO_MAXIMO_MANIFIESTO_BYTES + 1) as u64);
    let mut contenido = String::new();
    reader
        .read_to_string(&mut contenido)
        .map_err(|err| ErrorActualizacion::Red(format!("error leyendo respuesta: {err}")))?;

    if contenido.len() > TAMANO_MAXIMO_MANIFIESTO_BYTES {
        return Err(ErrorActualizacion::ManifiestoInvalido(
            "el archivo latest.json supera el tamaño máximo permitido".into(),
        ));
    }

    Ok(contenido)
}

/// Descarga un archivo en streaming hacia `destino` calculando su suma SHA-256 al vuelo.
pub fn descargar_archivo_con_sha256(
    url: &str,
    destino: &Path,
    max_bytes: u64,
    timeout: Duration,
) -> Result<(String, u64), ErrorActualizacion> {
    let agente = crear_agente(timeout);
    let respuesta = agente
        .get(url)
        .call()
        .map_err(|err| ErrorActualizacion::Red(err.to_string()))?;

    let mut reader = respuesta.into_body().into_reader();
    let mut archivo = File::create(destino).map_err(|err| {
        ErrorActualizacion::SistemaArchivos(format!(
            "no se pudo crear '{}': {err}",
            destino.display()
        ))
    })?;

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut total: u64 = 0;

    loop {
        let leidos = reader
            .read(&mut buffer)
            .map_err(|err| ErrorActualizacion::Red(format!("error durante la descarga: {err}")))?;
        if leidos == 0 {
            break;
        }
        total = total.saturating_add(leidos as u64);
        if total > max_bytes {
            return Err(ErrorActualizacion::Red(format!(
                "la descarga superó el límite máximo permitido ({max_bytes} bytes)"
            )));
        }
        hasher.update(&buffer[..leidos]);
        archivo.write_all(&buffer[..leidos]).map_err(|err| {
            ErrorActualizacion::SistemaArchivos(format!(
                "error al escribir '{}': {err}",
                destino.display()
            ))
        })?;
    }

    archivo
        .flush()
        .and_then(|()| archivo.sync_all())
        .map_err(|err| {
            ErrorActualizacion::SistemaArchivos(format!(
                "error al sincronizar '{}': {err}",
                destino.display()
            ))
        })?;

    let digest = hasher.finalize();
    Ok((codificar_hex(&digest), total))
}

pub fn codificar_hex(bytes: &[u8]) -> String {
    let mut salida = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut salida, "{b:02x}");
    }
    salida
}

pub fn copiar_con_limpieza(origen: &Path, destino: &Path) -> io::Result<()> {
    let mut entrada = File::open(origen)?;
    let mut salida = File::create(destino)?;
    io::copy(&mut entrada, &mut salida)?;
    salida.flush()?;
    salida.sync_all()?;
    Ok(())
}
