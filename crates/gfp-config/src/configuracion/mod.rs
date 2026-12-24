mod actualizaciones;
mod apariencia;
mod formato;
mod persistencia;
mod registro;

pub use actualizaciones::ActualizacionesConfig;
pub use apariencia::{AparienciaConfig, EstiloBordes, TamanoFuente};
pub use formato::{FormatoConfig, FormatoFecha, FormatoNumero, VistaInicial};
pub use registro::{DiasRetencion, NivelLog, RegistroConfig};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    pub apariencia: AparienciaConfig,
    pub formato: FormatoConfig,
    pub registro: RegistroConfig,
    pub actualizaciones: ActualizacionesConfig,
    pub base_datos_activa: Option<String>,
}
