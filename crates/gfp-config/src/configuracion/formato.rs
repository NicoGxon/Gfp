use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatoConfig {
    pub formato_fecha: FormatoFecha,
    pub formato_numero: FormatoNumero,
    pub moneda_predeterminada: Option<String>,
    pub vista_inicial: VistaInicial,
}

impl Default for FormatoConfig {
    fn default() -> Self {
        Self {
            formato_fecha: FormatoFecha::Iso,
            formato_numero: FormatoNumero::ComaDecimal,
            moneda_predeterminada: None,
            vista_inicial: VistaInicial::Resumen,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoFecha {
    Iso,
    Latam,
    Usa,
}

impl FormatoFecha {
    pub fn patron(self) -> &'static str {
        match self {
            Self::Iso => "%Y-%m-%d",
            Self::Latam => "%d/%m/%Y",
            Self::Usa => "%m/%d/%Y",
        }
    }

    pub const TODOS: [FormatoFecha; 3] =
        [FormatoFecha::Iso, FormatoFecha::Latam, FormatoFecha::Usa];

    pub fn etiqueta(self) -> &'static str {
        match self {
            FormatoFecha::Iso => "YYYY-MM-DD",
            FormatoFecha::Latam => "DD/MM/YYYY",
            FormatoFecha::Usa => "MM/DD/YYYY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoNumero {
    PuntoDecimal,
    ComaDecimal,
}

impl FormatoNumero {
    pub fn separadores(self) -> (char, char) {
        match self {
            Self::ComaDecimal => ('.', ','),
            Self::PuntoDecimal => (',', '.'),
        }
    }

    pub const TODOS: [FormatoNumero; 2] = [FormatoNumero::PuntoDecimal, FormatoNumero::ComaDecimal];

    pub fn etiqueta(self) -> &'static str {
        match self {
            FormatoNumero::PuntoDecimal => "1,234.56",
            FormatoNumero::ComaDecimal => "1.234,56",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VistaInicial {
    Resumen,
    Movimientos,
    Presupuesto,
    Cuentas,
    Catalogos,
}

impl VistaInicial {
    pub const TODAS: [VistaInicial; 5] = [
        VistaInicial::Resumen,
        VistaInicial::Movimientos,
        VistaInicial::Presupuesto,
        VistaInicial::Cuentas,
        VistaInicial::Catalogos,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            VistaInicial::Resumen => "Resumen",
            VistaInicial::Movimientos => "Movimientos",
            VistaInicial::Presupuesto => "Presupuesto",
            VistaInicial::Cuentas => "Cuentas",
            VistaInicial::Catalogos => "Catálogos",
        }
    }
}
