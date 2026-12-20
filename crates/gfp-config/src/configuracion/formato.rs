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

#[cfg(test)]
mod tests {
    use super::{FormatoConfig, FormatoFecha, FormatoNumero, VistaInicial};

    #[test]
    fn formato_fecha_numero_y_vista_inicial_roundtrip_toml_y_metadatos() {
        assert_eq!(FormatoFecha::Iso.patron(), "%Y-%m-%d");
        assert_eq!(FormatoFecha::Latam.patron(), "%d/%m/%Y");
        assert_eq!(FormatoFecha::Usa.patron(), "%m/%d/%Y");

        assert_eq!(FormatoNumero::ComaDecimal.separadores(), ('.', ','));
        assert_eq!(FormatoNumero::PuntoDecimal.separadores(), (',', '.'));

        for fecha in FormatoFecha::TODOS {
            assert!(!fecha.etiqueta().is_empty());
            let cfg = FormatoConfig {
                formato_fecha: fecha,
                ..Default::default()
            };
            let recargada: FormatoConfig = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
            assert_eq!(recargada.formato_fecha, fecha);
        }

        for numero in FormatoNumero::TODOS {
            assert!(!numero.etiqueta().is_empty());
            let cfg = FormatoConfig {
                formato_numero: numero,
                ..Default::default()
            };
            let recargada: FormatoConfig = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
            assert_eq!(recargada.formato_numero, numero);
        }

        for vista in VistaInicial::TODAS {
            assert!(!vista.etiqueta().is_empty());
            let cfg = FormatoConfig {
                vista_inicial: vista,
                ..Default::default()
            };
            let recargada: FormatoConfig = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
            assert_eq!(recargada.vista_inicial, vista);
        }
    }
}
