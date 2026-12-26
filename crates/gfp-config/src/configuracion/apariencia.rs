use std::fmt;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AparienciaConfig {
    /// Nombre del tema activo (ej. "Dark", "Light", "Catppuccin Mocha", "Kanagawa Wave", "One Dark Pro", "Nord" o un tema JSON del usuario).
    pub tema: String,
    /// Una clave ausente en TOML representa la opción «Sistema».
    #[serde(default)]
    pub fuente_ui: Option<String>,
    #[serde(default)]
    pub fuente_mono: Option<String>,
    pub tamano_fuente: TamanoFuente,
    pub estilo_bordes: EstiloBordes,
    pub opacidad: OpacidadVentana,
    pub efecto_fondo: EfectoFondo,
    pub sidebar_colapsada_inicio: bool,
}

impl AparienciaConfig {
    pub const TEMA_PREDETERMINADO: &'static str = "Catppuccin Mocha";
}

impl Default for AparienciaConfig {
    fn default() -> Self {
        Self {
            tema: Self::TEMA_PREDETERMINADO.into(),
            fuente_ui: None,
            fuente_mono: None,
            tamano_fuente: TamanoFuente::default(),
            estilo_bordes: EstiloBordes::Estandar,
            opacidad: OpacidadVentana::default(),
            efecto_fondo: EfectoFondo::Ninguno,
            sidebar_colapsada_inicio: false,
        }
    }
}

/// Tamaño base de la fuente en píxeles, acotado entre [`Self::MIN`] y [`Self::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct TamanoFuente(u16);

impl TamanoFuente {
    pub const MIN: u16 = 8;
    pub const MAX: u16 = 32;
    pub const PREDETERMINADO: u16 = 16;

    pub const fn nuevo(px: u16) -> Self {
        if px < Self::MIN {
            Self(Self::MIN)
        } else if px > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(px)
        }
    }

    /// Convierte un entero con signo positivo en `TamanoFuente`, acotándolo al rango seguro.
    pub fn desde_i64(valor: i64) -> Option<Self> {
        u64::try_from(valor).ok().and_then(Self::desde_u64)
    }

    /// Convierte un entero sin signo positivo en `TamanoFuente`, acotándolo al rango seguro.
    pub fn desde_u64(valor: u64) -> Option<Self> {
        if valor == 0 {
            return None;
        }
        let acotado = valor.clamp(u64::from(Self::MIN), u64::from(Self::MAX));
        u16::try_from(acotado).ok().map(Self::nuevo)
    }

    /// Convierte un número en punto flotante finito y positivo en `TamanoFuente`.
    pub fn desde_f64(valor: f64) -> Option<Self> {
        if !valor.is_finite() || valor <= 0.0 {
            return None;
        }
        let acotado = valor
            .round()
            .clamp(f64::from(Self::MIN), f64::from(Self::MAX));
        Some(Self::nuevo(acotado as u16))
    }

    /// Interpreta un texto numérico al confirmar la entrada del usuario.
    pub fn desde_texto(texto: &str) -> Option<Self> {
        texto.trim().parse::<f64>().ok().and_then(Self::desde_f64)
    }

    /// Interpreta un texto durante la escritura en vivo sin aplicar valores
    /// menores a [`Self::MIN`], evitando encoger la interfaz al teclear dígitos iniciales.
    pub fn desde_texto_en_vivo(texto: &str) -> Option<Self> {
        let valor = texto.trim().parse::<u64>().ok()?;
        (valor >= u64::from(Self::MIN))
            .then(|| Self::desde_u64(valor))
            .flatten()
    }

    pub const fn valor(self) -> u16 {
        self.0
    }

    pub const fn pixeles(self) -> f32 {
        self.0 as f32
    }
}

impl Default for TamanoFuente {
    fn default() -> Self {
        Self(Self::PREDETERMINADO)
    }
}

impl<'de> Deserialize<'de> for TamanoFuente {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct TamanoFuenteVisitor;

        impl Visitor<'_> for TamanoFuenteVisitor {
            type Value = TamanoFuente;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "un tamaño en píxeles entre {} y {}",
                    TamanoFuente::MIN,
                    TamanoFuente::MAX
                )
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                TamanoFuente::desde_i64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Signed(v), &self))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                TamanoFuente::desde_u64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Unsigned(v), &self))
            }

            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                TamanoFuente::desde_f64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Float(v), &self))
            }
        }

        deserializer.deserialize_any(TamanoFuenteVisitor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstiloBordes {
    Cuadrado,
    Sutil,
    Estandar,
    Redondeado,
}

impl EstiloBordes {
    pub const TODOS: [EstiloBordes; 4] = [
        EstiloBordes::Cuadrado,
        EstiloBordes::Sutil,
        EstiloBordes::Estandar,
        EstiloBordes::Redondeado,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            EstiloBordes::Cuadrado => "Cuadrado",
            EstiloBordes::Sutil => "Sutil",
            EstiloBordes::Estandar => "Estándar",
            EstiloBordes::Redondeado => "Redondeado",
        }
    }

    pub fn radio_px(self) -> (f32, f32) {
        match self {
            EstiloBordes::Cuadrado => (0.0, 0.0),
            EstiloBordes::Sutil => (4.0, 6.0),
            EstiloBordes::Estandar => (6.0, 8.0),
            EstiloBordes::Redondeado => (12.0, 16.0),
        }
    }
}

/// Opacidad de la ventana en porcentaje entero, acotada entre [`Self::MIN`] y [`Self::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct OpacidadVentana(u8);

impl OpacidadVentana {
    pub const MIN: u8 = 30;
    pub const MAX: u8 = 100;
    pub const PREDETERMINADO: u8 = 100;

    pub const fn nuevo(porcentaje: u8) -> Self {
        if porcentaje < Self::MIN {
            Self(Self::MIN)
        } else if porcentaje > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(porcentaje)
        }
    }

    /// Convierte un entero con signo positivo en `OpacidadVentana`, acotándolo al rango seguro.
    pub fn desde_i64(valor: i64) -> Option<Self> {
        u64::try_from(valor).ok().and_then(Self::desde_u64)
    }

    /// Convierte un entero sin signo positivo en `OpacidadVentana`, acotándolo al rango seguro.
    pub fn desde_u64(valor: u64) -> Option<Self> {
        if valor == 0 {
            return None;
        }
        let acotado = valor.clamp(u64::from(Self::MIN), u64::from(Self::MAX));
        u8::try_from(acotado).ok().map(Self::nuevo)
    }

    /// Convierte un número en punto flotante finito y positivo en `OpacidadVentana`.
    pub fn desde_f64(valor: f64) -> Option<Self> {
        if !valor.is_finite() || valor <= 0.0 {
            return None;
        }
        let acotado = valor
            .round()
            .clamp(f64::from(Self::MIN), f64::from(Self::MAX));
        Some(Self::nuevo(acotado as u8))
    }

    pub const fn valor(self) -> u8 {
        self.0
    }

    pub const fn factor(self) -> f32 {
        self.0 as f32 / 100.0
    }

    pub const fn es_opaca(self) -> bool {
        self.0 == Self::MAX
    }
}

impl Default for OpacidadVentana {
    fn default() -> Self {
        Self(Self::PREDETERMINADO)
    }
}

impl<'de> Deserialize<'de> for OpacidadVentana {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct OpacidadVentanaVisitor;

        impl Visitor<'_> for OpacidadVentanaVisitor {
            type Value = OpacidadVentana;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "un porcentaje de opacidad entre {} y {}",
                    OpacidadVentana::MIN,
                    OpacidadVentana::MAX
                )
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                OpacidadVentana::desde_i64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Signed(v), &self))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                OpacidadVentana::desde_u64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Unsigned(v), &self))
            }

            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                OpacidadVentana::desde_f64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Float(v), &self))
            }
        }

        deserializer.deserialize_any(OpacidadVentanaVisitor)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EfectoFondo {
    #[default]
    Ninguno,
    Desenfoque,
}

impl EfectoFondo {
    pub const TODOS: [EfectoFondo; 2] = [EfectoFondo::Ninguno, EfectoFondo::Desenfoque];

    pub fn etiqueta(self) -> &'static str {
        match self {
            EfectoFondo::Ninguno => "Ninguno",
            EfectoFondo::Desenfoque => "Desenfoque",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AparienciaConfig, EfectoFondo, EstiloBordes, OpacidadVentana, TamanoFuente};

    #[test]
    fn parseo_en_vivo_evita_saltos_en_digitos_iniciales() {
        assert_eq!(TamanoFuente::desde_texto_en_vivo(""), None);
        assert_eq!(TamanoFuente::desde_texto_en_vivo("1"), None);
        assert_eq!(TamanoFuente::desde_texto_en_vivo("7"), None);
        assert_eq!(
            TamanoFuente::desde_texto_en_vivo("8"),
            Some(TamanoFuente::nuevo(8))
        );
        assert_eq!(
            TamanoFuente::desde_texto_en_vivo("20"),
            Some(TamanoFuente::nuevo(20))
        );
        assert_eq!(
            TamanoFuente::desde_texto_en_vivo("45"),
            Some(TamanoFuente::nuevo(TamanoFuente::MAX))
        );
        assert_eq!(TamanoFuente::desde_texto_en_vivo("-10"), None);
    }

    #[test]
    fn parseo_al_confirmar_rechaza_valores_invalidos_y_acota_positivos() {
        assert_eq!(
            TamanoFuente::desde_texto("5"),
            Some(TamanoFuente::nuevo(TamanoFuente::MIN))
        );
        assert_eq!(
            TamanoFuente::desde_texto("18.6"),
            Some(TamanoFuente::nuevo(19))
        );
        assert_eq!(
            TamanoFuente::desde_texto("100"),
            Some(TamanoFuente::nuevo(TamanoFuente::MAX))
        );
        assert_eq!(TamanoFuente::nuevo(16).pixeles(), 16.0);
        for invalido in ["0", "-5", "abc"] {
            assert_eq!(TamanoFuente::desde_texto(invalido), None);
        }
        for no_finito in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(TamanoFuente::desde_f64(no_finito), None);
        }
    }

    #[test]
    fn toml_acota_tamano_fuente_y_preserva_todos_los_estilos_de_bordes() {
        let desde_toml = |valor: &str| {
            let contenido = format!("tamano_fuente = {valor}\n");
            toml::from_str::<AparienciaConfig>(&contenido).map(|c| c.tamano_fuente.valor())
        };

        assert_eq!(desde_toml("8"), Ok(8));
        assert_eq!(desde_toml("21"), Ok(21));
        assert_eq!(desde_toml("32"), Ok(32));
        assert_eq!(desde_toml("4"), Ok(TamanoFuente::MIN));
        assert_eq!(desde_toml("64"), Ok(TamanoFuente::MAX));
        assert_eq!(desde_toml("17.6"), Ok(18));
        assert!(desde_toml("0").is_err());
        assert!(desde_toml("-10").is_err());
        assert!(desde_toml("\"normal\"").is_err());

        for estilo in EstiloBordes::TODOS {
            assert!(!estilo.etiqueta().is_empty());
            let (menor, mayor) = estilo.radio_px();
            assert!(menor <= mayor);

            let cfg = AparienciaConfig {
                estilo_bordes: estilo,
                ..Default::default()
            };
            let texto = toml::to_string(&cfg).unwrap();
            let recargada: AparienciaConfig = toml::from_str(&texto).unwrap();
            assert_eq!(recargada.estilo_bordes, estilo);
        }
    }

    #[test]
    fn opacidad_acota_extremos_calcula_factor_y_rechaza_invalidos() {
        assert_eq!(OpacidadVentana::default(), OpacidadVentana::nuevo(100));
        assert!(OpacidadVentana::default().es_opaca());
        assert!(!OpacidadVentana::nuevo(99).es_opaca());
        assert_eq!(OpacidadVentana::nuevo(0).valor(), OpacidadVentana::MIN);
        assert_eq!(OpacidadVentana::nuevo(29).valor(), OpacidadVentana::MIN);
        assert_eq!(OpacidadVentana::nuevo(30).valor(), 30);
        assert_eq!(OpacidadVentana::nuevo(85).valor(), 85);
        assert_eq!(OpacidadVentana::nuevo(150).valor(), OpacidadVentana::MAX);
        assert!((OpacidadVentana::nuevo(75).factor() - 0.75).abs() < f32::EPSILON);

        for no_finito in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -10.0] {
            assert_eq!(OpacidadVentana::desde_f64(no_finito), None);
        }
    }

    #[test]
    fn toml_acota_opacidad_y_preserva_todos_los_efectos_de_fondo() {
        let desde_toml = |valor: &str| {
            let contenido = format!("opacidad = {valor}\n");
            toml::from_str::<AparienciaConfig>(&contenido).map(|c| c.opacidad.valor())
        };

        assert_eq!(desde_toml("30"), Ok(30));
        assert_eq!(desde_toml("85"), Ok(85));
        assert_eq!(desde_toml("100"), Ok(100));
        assert_eq!(desde_toml("10"), Ok(OpacidadVentana::MIN));
        assert_eq!(desde_toml("180"), Ok(OpacidadVentana::MAX));
        assert_eq!(desde_toml("84.6"), Ok(85));
        assert!(desde_toml("0").is_err());
        assert!(desde_toml("-15").is_err());
        assert!(desde_toml("\"alta\"").is_err());

        for efecto in EfectoFondo::TODOS {
            assert!(!efecto.etiqueta().is_empty());

            let cfg = AparienciaConfig {
                efecto_fondo: efecto,
                ..Default::default()
            };
            let texto = toml::to_string(&cfg).unwrap();
            let recargada: AparienciaConfig = toml::from_str(&texto).unwrap();
            assert_eq!(recargada.efecto_fondo, efecto);
        }
    }
}
