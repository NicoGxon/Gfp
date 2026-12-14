use std::fmt;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AparienciaConfig {
    /// Nombre del tema activo (ej. "Dark", "Light", "Catppuccin Mocha", "Gruvbox Dark", "Neon" o un tema JSON del usuario).
    pub tema: String,
    /// Una clave ausente en TOML representa la opción «Sistema».
    #[serde(default)]
    pub fuente_ui: Option<String>,
    #[serde(default)]
    pub fuente_mono: Option<String>,
    pub tamano_fuente: TamanoFuente,
    pub estilo_bordes: EstiloBordes,
    pub sidebar_colapsada_inicio: bool,
}

impl AparienciaConfig {
    pub const TEMA_PREDETERMINADO: &'static str = "Catppuccin Mocha";
}

impl Default for AparienciaConfig {
    fn default() -> Self {
        Self {
            tema: Self::TEMA_PREDETERMINADO.into(),
            fuente_ui: Some("Radio Canada".to_string()),
            fuente_mono: Some("Katagami Mono".to_string()),
            tamano_fuente: TamanoFuente::default(),
            estilo_bordes: EstiloBordes::Estandar,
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
                    "un tamaño en píxeles entre {} y {} (o 'pequeno', 'normal', 'grande')",
                    TamanoFuente::MIN,
                    TamanoFuente::MAX
                )
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if v <= 0 {
                    return Err(E::invalid_value(de::Unexpected::Signed(v), &self));
                }
                let acotado = v.clamp(i64::from(TamanoFuente::MIN), i64::from(TamanoFuente::MAX));
                Ok(TamanoFuente::nuevo(acotado as u16))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if v == 0 {
                    return Err(E::invalid_value(de::Unexpected::Unsigned(v), &self));
                }
                let acotado = v.clamp(u64::from(TamanoFuente::MIN), u64::from(TamanoFuente::MAX));
                Ok(TamanoFuente::nuevo(acotado as u16))
            }

            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if !v.is_finite() || v <= 0.0 {
                    return Err(E::invalid_value(de::Unexpected::Float(v), &self));
                }
                let acotado = v
                    .round()
                    .clamp(f64::from(TamanoFuente::MIN), f64::from(TamanoFuente::MAX));
                Ok(TamanoFuente::nuevo(acotado as u16))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                match v {
                    "pequeno" => Ok(TamanoFuente::nuevo(14)),
                    "normal" => Ok(TamanoFuente::nuevo(16)),
                    "grande" => Ok(TamanoFuente::nuevo(18)),
                    _ => Err(E::unknown_variant(v, &["pequeno", "normal", "grande"])),
                }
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
