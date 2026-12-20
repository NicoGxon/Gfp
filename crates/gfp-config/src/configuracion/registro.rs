use std::fmt;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegistroConfig {
    pub nivel: NivelLog,
    pub archivo_habilitado: bool,
    pub dias_retencion: DiasRetencion,
}

impl Default for RegistroConfig {
    fn default() -> Self {
        Self {
            nivel: NivelLog::Info,
            archivo_habilitado: true,
            dias_retencion: DiasRetencion::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NivelLog {
    Off,
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl NivelLog {
    pub const TODOS: [NivelLog; 6] = [
        NivelLog::Off,
        NivelLog::Error,
        NivelLog::Warn,
        NivelLog::Info,
        NivelLog::Debug,
        NivelLog::Trace,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            NivelLog::Off => "Desactivado",
            NivelLog::Error => "Solo errores",
            NivelLog::Warn => "Advertencias",
            NivelLog::Info => "Información",
            NivelLog::Debug => "Depuración",
            NivelLog::Trace => "Detallado",
        }
    }

    /// Directiva compatible con `tracing_subscriber::EnvFilter`.
    pub fn directiva(self) -> &'static str {
        match self {
            NivelLog::Off => "off",
            NivelLog::Error => "error",
            NivelLog::Warn => "warn",
            NivelLog::Info => "info",
            NivelLog::Debug => "debug",
            NivelLog::Trace => "trace",
        }
    }
}

/// Días de retención para archivos de registro rotados, acotados entre [`Self::MIN`] y [`Self::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct DiasRetencion(u16);

impl DiasRetencion {
    pub const MIN: u16 = 1;
    pub const MAX: u16 = 365;
    pub const PREDETERMINADO: u16 = 14;

    pub const fn nuevo(dias: u16) -> Self {
        if dias < Self::MIN {
            Self(Self::MIN)
        } else if dias > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(dias)
        }
    }

    pub fn desde_i64(valor: i64) -> Option<Self> {
        u64::try_from(valor).ok().and_then(Self::desde_u64)
    }

    pub fn desde_u64(valor: u64) -> Option<Self> {
        if valor == 0 {
            return None;
        }
        let acotado = valor.clamp(u64::from(Self::MIN), u64::from(Self::MAX));
        u16::try_from(acotado).ok().map(Self::nuevo)
    }

    pub const fn valor(self) -> u16 {
        self.0
    }
}

impl Default for DiasRetencion {
    fn default() -> Self {
        Self(Self::PREDETERMINADO)
    }
}

impl<'de> Deserialize<'de> for DiasRetencion {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct DiasRetencionVisitor;

        impl Visitor<'_> for DiasRetencionVisitor {
            type Value = DiasRetencion;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "un número entero de días entre {} y {}",
                    DiasRetencion::MIN,
                    DiasRetencion::MAX
                )
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                DiasRetencion::desde_i64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Signed(v), &self))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                DiasRetencion::desde_u64(v)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Unsigned(v), &self))
            }
        }

        deserializer.deserialize_any(DiasRetencionVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::{DiasRetencion, NivelLog, RegistroConfig};

    #[test]
    fn valores_por_defecto_son_seguros() {
        let cfg = RegistroConfig::default();
        assert_eq!(cfg.nivel, NivelLog::Info);
        assert!(cfg.archivo_habilitado);
        assert_eq!(cfg.dias_retencion, DiasRetencion::nuevo(14));
    }

    #[test]
    fn dias_retencion_acota_extremos_y_rechaza_cero_o_negativos() {
        assert_eq!(DiasRetencion::nuevo(0), DiasRetencion::nuevo(DiasRetencion::MIN));
        assert_eq!(
            DiasRetencion::nuevo(999),
            DiasRetencion::nuevo(DiasRetencion::MAX)
        );
        assert_eq!(DiasRetencion::desde_i64(0), None);
        assert_eq!(DiasRetencion::desde_i64(-3), None);
        assert_eq!(DiasRetencion::desde_u64(30), Some(DiasRetencion::nuevo(30)));
        assert_eq!(
            DiasRetencion::desde_u64(1000),
            Some(DiasRetencion::nuevo(DiasRetencion::MAX))
        );
    }

    #[test]
    fn toml_acota_dias_retencion_y_preserva_todos_los_niveles() {
        let desde_toml = |valor: &str| {
            let contenido = format!("dias_retencion = {valor}\n");
            toml::from_str::<RegistroConfig>(&contenido).map(|c| c.dias_retencion.valor())
        };

        assert_eq!(desde_toml("1"), Ok(1));
        assert_eq!(desde_toml("14"), Ok(14));
        assert_eq!(desde_toml("365"), Ok(365));
        assert_eq!(desde_toml("900"), Ok(DiasRetencion::MAX));
        assert!(desde_toml("0").is_err());
        assert!(desde_toml("-5").is_err());
        assert!(desde_toml("\"dos semanas\"").is_err());

        for nivel in NivelLog::TODOS {
            assert!(!nivel.etiqueta().is_empty());
            assert!(!nivel.directiva().is_empty());
            let cfg = RegistroConfig {
                nivel,
                ..Default::default()
            };
            let recargada: RegistroConfig =
                toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
            assert_eq!(recargada.nivel, nivel);
        }
    }
}
