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
            tamano_fuente: TamanoFuente::Normal,
            estilo_bordes: EstiloBordes::Estandar,
            sidebar_colapsada_inicio: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TamanoFuente {
    Pequeno,
    Normal,
    Grande,
}

impl TamanoFuente {
    pub const TODOS: [TamanoFuente; 3] = [
        TamanoFuente::Pequeno,
        TamanoFuente::Normal,
        TamanoFuente::Grande,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            TamanoFuente::Pequeno => "Pequeño (14px)",
            TamanoFuente::Normal => "Normal (16px)",
            TamanoFuente::Grande => "Grande (18px)",
        }
    }

    pub fn pixeles(self) -> f32 {
        match self {
            TamanoFuente::Pequeno => 14.0,
            TamanoFuente::Normal => 16.0,
            TamanoFuente::Grande => 18.0,
        }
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
