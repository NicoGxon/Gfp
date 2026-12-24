use std::fmt;
use std::path::PathBuf;

/// Errores posibles al consultar, descargar o instalar una actualización de GFP.
#[derive(Debug)]
pub enum ErrorActualizacion {
    Red(String),
    ManifiestoNoDisponible,
    ManifiestoInvalido(String),
    PlataformaNoSoportada(String),
    UrlNoPermitida(String),
    IntegridadInvalida { esperado: String, obtenido: String },
    SinPermisosEscritura(PathBuf),
    Extraccion(String),
    VerificacionBinario(String),
    SistemaArchivos(String),
}

impl fmt::Display for ErrorActualizacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Red(msg) => write!(f, "Error de conexión al consultar actualizaciones: {msg}"),
            Self::ManifiestoNoDisponible => write!(
                f,
                "Aún no hay un manifiesto de actualización publicado en el último release."
            ),
            Self::ManifiestoInvalido(msg) => {
                write!(f, "El manifiesto de actualización no es válido: {msg}")
            }
            Self::PlataformaNoSoportada(target) => write!(
                f,
                "No hay un paquete oficial disponible para esta plataforma ({target})."
            ),
            Self::UrlNoPermitida(url) => write!(
                f,
                "La URL de descarga no pertenece a un origen permitido: {url}"
            ),
            Self::IntegridadInvalida { esperado, obtenido } => write!(
                f,
                "La verificación SHA-256 falló (esperado {esperado}, obtenido {obtenido})."
            ),
            Self::SinPermisosEscritura(ruta) => write!(
                f,
                "No tienes permisos de escritura sobre '{}'. Actualiza GFP manualmente o reinstálalo con install.sh.",
                ruta.display()
            ),
            Self::Extraccion(msg) => {
                write!(f, "No se pudo extraer el paquete de actualización: {msg}")
            }
            Self::VerificacionBinario(msg) => write!(
                f,
                "El binario descargado no superó la verificación previa: {msg}"
            ),
            Self::SistemaArchivos(msg) => {
                write!(f, "Error al aplicar la actualización en disco: {msg}")
            }
        }
    }
}

impl std::error::Error for ErrorActualizacion {}
