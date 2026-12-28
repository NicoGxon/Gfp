use serde::{Deserialize, Serialize};

use super::entero_acotado::definir_entero_acotado;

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
            efecto_fondo: EfectoFondo::default(),
            sidebar_colapsada_inicio: false,
        }
    }
}

definir_entero_acotado! {
    /// Tamaño base de la fuente en píxeles, acotado entre [`Self::MIN`] y [`Self::MAX`].
    pub struct TamanoFuente(u16) {
        min: 8,
        max: 32,
        predeterminado: 16,
        descripcion: "un tamaño en píxeles",
        flotantes: true,
    }
}

impl TamanoFuente {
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

    pub const fn pixeles(self) -> f32 {
        self.0 as f32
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

    pub fn radio_ventana_px(self) -> f32 {
        match self {
            EstiloBordes::Cuadrado => 0.0,
            EstiloBordes::Sutil => 6.0,
            EstiloBordes::Estandar => 10.0,
            EstiloBordes::Redondeado => 14.0,
        }
    }
}

definir_entero_acotado! {
    /// Opacidad de la ventana en porcentaje entero, acotada entre [`Self::MIN`] y [`Self::MAX`].
    pub struct OpacidadVentana(u8) {
        min: 30,
        max: 100,
        predeterminado: 100,
        descripcion: "un porcentaje de opacidad",
        flotantes: true,
    }
}

impl OpacidadVentana {
    pub const fn factor(self) -> f32 {
        self.0 as f32 / 100.0
    }

    pub const fn es_opaca(self) -> bool {
        self.0 == Self::MAX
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

        let mut radio_ventana_anterior = -1.0_f32;
        for estilo in EstiloBordes::TODOS {
            assert!(!estilo.etiqueta().is_empty());
            let (menor, mayor) = estilo.radio_px();
            assert!(menor <= mayor);
            let ventana = estilo.radio_ventana_px();
            assert!(ventana > radio_ventana_anterior);
            radio_ventana_anterior = ventana;

            let cfg = AparienciaConfig {
                estilo_bordes: estilo,
                ..Default::default()
            };
            let texto = toml::to_string(&cfg).unwrap();
            let recargada: AparienciaConfig = toml::from_str(&texto).unwrap();
            assert_eq!(recargada.estilo_bordes, estilo);
        }
        assert_eq!(EstiloBordes::Cuadrado.radio_ventana_px(), 0.0);
        assert_eq!(EstiloBordes::Sutil.radio_ventana_px(), 6.0);
        assert_eq!(EstiloBordes::Estandar.radio_ventana_px(), 10.0);
        assert_eq!(EstiloBordes::Redondeado.radio_ventana_px(), 14.0);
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

        assert_eq!(OpacidadVentana::desde_f32(74.6), Some(OpacidadVentana::nuevo(75)));
        assert_eq!(OpacidadVentana::desde_f32(f32::NAN), None);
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
