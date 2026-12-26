/// Genera un tipo entero positivo acotado a `[MIN, MAX]` con serialización transparente
/// y deserialización tolerante que acota positivos al rango y rechaza cero, negativos
/// o tipos incompatibles.
macro_rules! definir_entero_acotado {
    (
        $(#[$meta:meta])*
        pub struct $nombre:ident($base:ty) {
            min: $min:expr,
            max: $max:expr,
            predeterminado: $predeterminado:expr,
            descripcion: $descripcion:expr,
            flotantes: $flotantes:tt $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
        #[serde(transparent)]
        pub struct $nombre($base);

        impl $nombre {
            pub const MIN: $base = $min;
            pub const MAX: $base = $max;
            pub const PREDETERMINADO: $base = $predeterminado;

            pub const fn nuevo(valor: $base) -> Self {
                if valor < Self::MIN {
                    Self(Self::MIN)
                } else if valor > Self::MAX {
                    Self(Self::MAX)
                } else {
                    Self(valor)
                }
            }

            /// Convierte un entero con signo positivo acotándolo al rango seguro.
            pub fn desde_i64(valor: i64) -> Option<Self> {
                u64::try_from(valor).ok().and_then(Self::desde_u64)
            }

            /// Convierte un entero sin signo positivo acotándolo al rango seguro.
            pub fn desde_u64(valor: u64) -> Option<Self> {
                if valor == 0 {
                    return None;
                }
                let acotado = valor.clamp(u64::from(Self::MIN), u64::from(Self::MAX));
                <$base>::try_from(acotado).ok().map(Self::nuevo)
            }

            definir_entero_acotado!(@metodos_flotantes $base, $flotantes);

            pub const fn valor(self) -> $base {
                self.0
            }
        }

        impl Default for $nombre {
            fn default() -> Self {
                Self(Self::PREDETERMINADO)
            }
        }

        impl<'de> serde::Deserialize<'de> for $nombre {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                struct EnteroAcotadoVisitor;

                impl serde::de::Visitor<'_> for EnteroAcotadoVisitor {
                    type Value = $nombre;

                    fn expecting(
                        &self,
                        formatter: &mut std::fmt::Formatter<'_>,
                    ) -> std::fmt::Result {
                        write!(
                            formatter,
                            "{} entre {} y {}",
                            $descripcion,
                            $nombre::MIN,
                            $nombre::MAX
                        )
                    }

                    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
                    where
                        E: serde::de::Error,
                    {
                        $nombre::desde_i64(v).ok_or_else(|| {
                            E::invalid_value(serde::de::Unexpected::Signed(v), &self)
                        })
                    }

                    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
                    where
                        E: serde::de::Error,
                    {
                        $nombre::desde_u64(v).ok_or_else(|| {
                            E::invalid_value(serde::de::Unexpected::Unsigned(v), &self)
                        })
                    }

                    definir_entero_acotado!(@visitor_flotantes $nombre, $flotantes);
                }

                deserializer.deserialize_any(EnteroAcotadoVisitor)
            }
        }
    };

    (@metodos_flotantes $base:ty, true) => {
        /// Convierte un número en punto flotante finito y positivo acotándolo al rango seguro.
        pub fn desde_f64(valor: f64) -> Option<Self> {
            if !valor.is_finite() || valor <= 0.0 {
                return None;
            }
            let acotado = valor
                .round()
                .clamp(f64::from(Self::MIN), f64::from(Self::MAX));
            Some(Self::nuevo(acotado as $base))
        }

        /// Convierte un `f32` finito y positivo acotándolo al rango seguro.
        pub fn desde_f32(valor: f32) -> Option<Self> {
            Self::desde_f64(f64::from(valor))
        }
    };
    (@metodos_flotantes $base:ty, false) => {};

    (@visitor_flotantes $nombre:ident, true) => {
        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            $nombre::desde_f64(v)
                .ok_or_else(|| E::invalid_value(serde::de::Unexpected::Float(v), &self))
        }
    };
    (@visitor_flotantes $nombre:ident, false) => {};
}

pub(super) use definir_entero_acotado;
