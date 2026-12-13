mod apariencia;
mod formato;
mod persistencia;

pub use apariencia::{AparienciaConfig, EstiloBordes, TamanoFuente};
pub use formato::{FormatoConfig, FormatoFecha, FormatoNumero, VistaInicial};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    pub apariencia: AparienciaConfig,
    pub formato: FormatoConfig,
    pub base_datos_activa: Option<String>,
}
