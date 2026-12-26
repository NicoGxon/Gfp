mod actualizaciones;
mod apariencia;
mod entero_acotado;
mod formato;
mod persistencia;
mod registro;

pub use actualizaciones::ActualizacionesConfig;
pub use apariencia::{AparienciaConfig, EfectoFondo, EstiloBordes, OpacidadVentana, TamanoFuente};
pub use formato::{FormatoConfig, FormatoFecha, FormatoNumero, VistaInicial};
pub use registro::{DiasRetencion, NivelLog, RegistroConfig};

use serde::{Deserialize, Serialize};

/// Agrupa las preferencias editables del usuario, separadas del estado de sesión (`base_datos_activa`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Preferencias {
    pub apariencia: AparienciaConfig,
    pub formato: FormatoConfig,
    pub registro: RegistroConfig,
    pub actualizaciones: ActualizacionesConfig,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    pub apariencia: AparienciaConfig,
    pub formato: FormatoConfig,
    pub registro: RegistroConfig,
    pub actualizaciones: ActualizacionesConfig,
    pub base_datos_activa: Option<String>,
}

impl Configuracion {
    /// Extrae una copia de las preferencias editables sin incluir `base_datos_activa`.
    pub fn preferencias(&self) -> Preferencias {
        Preferencias {
            apariencia: self.apariencia.clone(),
            formato: self.formato.clone(),
            registro: self.registro.clone(),
            actualizaciones: self.actualizaciones.clone(),
        }
    }

    /// Reemplaza las secciones de preferencias preservando `base_datos_activa`.
    pub fn aplicar_preferencias(&mut self, preferencias: Preferencias) {
        self.apariencia = preferencias.apariencia;
        self.formato = preferencias.formato;
        self.registro = preferencias.registro;
        self.actualizaciones = preferencias.actualizaciones;
    }
}
