use std::fs;
use std::io;

use serde::{Deserialize, Serialize};

use crate::DirectorioApp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    pub apariencia: AparienciaConfig,
    pub formato: FormatoConfig,
    pub base_datos_activa: Option<String>,
}

impl Default for Configuracion {
    fn default() -> Self {
        Self {
            apariencia: AparienciaConfig::default(),
            formato: FormatoConfig::default(),
            base_datos_activa: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AparienciaConfig {
    /// Nombre del tema activo (ej. "Dark", "Light", "Catppuccin Mocha", "Gruvbox Dark", "Neon" o un tema JSON del usuario).
    pub tema: String,
    /// Nombre de la familia tipográfica de la interfaz (None = predeterminada embebida "Radio Canada").
    pub fuente_ui: Option<String>,
    /// Nombre de la familia monoespaciada (None = predeterminada embebida "Katagami Mono").
    pub fuente_mono: Option<String>,
    pub tamano_fuente: TamanoFuente,
    pub estilo_bordes: EstiloBordes,
    pub sidebar_colapsada_inicio: bool,
}

impl Default for AparienciaConfig {
    fn default() -> Self {
        Self {
            tema: "Catppuccin Mocha".to_string(),
            fuente_ui: Some("Radio Canada".to_string()),
            fuente_mono: Some("Katagami Mono".to_string()),
            tamano_fuente: TamanoFuente::Normal,
            estilo_bordes: EstiloBordes::Estandar,
            sidebar_colapsada_inicio: false,
        }
    }
}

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
            formato_numero: FormatoNumero::PuntoDecimal,
            moneda_predeterminada: None,
            vista_inicial: VistaInicial::Resumen,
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
    Estandar,
    Redondeado,
}

impl EstiloBordes {
    pub const TODOS: [EstiloBordes; 3] = [
        EstiloBordes::Cuadrado,
        EstiloBordes::Estandar,
        EstiloBordes::Redondeado,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            EstiloBordes::Cuadrado => "Cuadrado",
            EstiloBordes::Estandar => "Estándar",
            EstiloBordes::Redondeado => "Redondeado",
        }
    }

    pub fn radio_px(self) -> (f32, f32) {
        match self {
            EstiloBordes::Cuadrado => (2.0, 4.0),
            EstiloBordes::Estandar => (6.0, 8.0),
            EstiloBordes::Redondeado => (12.0, 16.0),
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
    pub const TODOS: [FormatoFecha; 3] = [FormatoFecha::Iso, FormatoFecha::Latam, FormatoFecha::Usa];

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
    Cuentas,
    Catalogos,
}

impl VistaInicial {
    pub const TODAS: [VistaInicial; 4] = [
        VistaInicial::Resumen,
        VistaInicial::Movimientos,
        VistaInicial::Cuentas,
        VistaInicial::Catalogos,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            VistaInicial::Resumen => "Resumen",
            VistaInicial::Movimientos => "Movimientos",
            VistaInicial::Cuentas => "Cuentas",
            VistaInicial::Catalogos => "Catálogos",
        }
    }
}

impl Configuracion {
    /// Carga `config.toml` desde el directorio de la aplicación.
    /// Si el archivo aún no existe, crea uno con los valores por defecto y lo devuelve.
    pub fn cargar(directorio: &DirectorioApp) -> Result<Self, String> {
        let ruta = directorio.archivo_config();
        if !ruta.exists() {
            let defecto = Self::default();
            let _ = defecto.guardar(directorio);
            return Ok(defecto);
        }

        let contenido = fs::read_to_string(&ruta)
            .map_err(|e| format!("No se pudo leer '{}': {}", ruta.display(), e))?;

        toml::from_str(&contenido)
            .map_err(|e| format!("Error al parsear '{}': {}", ruta.display(), e))
    }

    /// Guarda la configuración en `config.toml` de forma legible.
    pub fn guardar(&self, directorio: &DirectorioApp) -> Result<(), String> {
        let ruta = directorio.archivo_config();
        let contenido = toml::to_string_pretty(self)
            .map_err(|e| format!("No se pudo serializar la configuración: {}", e))?;

        escribir_atomico(&ruta, &contenido)
            .map_err(|e| format!("No se pudo escribir '{}': {}", ruta.display(), e))
    }
}

fn escribir_atomico(ruta: &std::path::Path, contenido: &str) -> io::Result<()> {
    let tmp = ruta.with_extension("toml.tmp");
    fs::write(&tmp, contenido)?;
    fs::rename(&tmp, ruta)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn dir_temporal(nombre: &str) -> DirectorioApp {
        let mut ruta = env::temp_dir();
        ruta.push(format!("gfp_cfg_test_{nombre}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&ruta);
        DirectorioApp::desde_raiz(ruta).expect("Debe crear directorio temporal")
    }

    #[test]
    fn cargar_crea_config_por_defecto_si_no_existe() {
        let dir = dir_temporal("defecto");
        let cfg = Configuracion::cargar(&dir).expect("Debe cargar configuración por defecto");

        assert_eq!(cfg, Configuracion::default());
        assert!(dir.archivo_config().is_file());

        let _ = fs::remove_dir_all(dir.raiz());
    }

    #[test]
    fn guardar_y_recargar_preserva_todos_los_campos() {
        let dir = dir_temporal("roundtrip");
        let mut cfg = Configuracion::default();
        cfg.apariencia.tema = "Gruvbox Dark".to_string();
        cfg.apariencia.fuente_ui = Some("Minipax".to_string());
        cfg.apariencia.fuente_mono = Some("Katagami Mono".to_string());
        cfg.apariencia.tamano_fuente = TamanoFuente::Grande;
        cfg.apariencia.estilo_bordes = EstiloBordes::Redondeado;
        cfg.apariencia.sidebar_colapsada_inicio = true;
        cfg.formato.formato_fecha = FormatoFecha::Latam;
        cfg.formato.formato_numero = FormatoNumero::ComaDecimal;
        cfg.formato.moneda_predeterminada = Some("COP".to_string());
        cfg.formato.vista_inicial = VistaInicial::Movimientos;
        cfg.base_datos_activa = Some("negocio.db".to_string());

        cfg.guardar(&dir).expect("Debe guardar config.toml");
        let recargada = Configuracion::cargar(&dir).expect("Debe recargar config.toml");

        assert_eq!(recargada, cfg);

        let _ = fs::remove_dir_all(dir.raiz());
    }
}
