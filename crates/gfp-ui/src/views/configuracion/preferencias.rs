use gfp_config::{AparienciaConfig, Configuracion, EstiloBordes, TamanoFuente};

use crate::app::Seccion;

/// Valores del borrador, independientes de las etiquetas y de los controles de GPUI.
#[derive(Clone)]
pub(super) struct Preferencias {
    pub tema: String,
    pub bordes: Bordes,
    pub fuente_ui: Option<String>,
    pub fuente_mono: Option<String>,
    pub tamano_px: u8,
    pub vista_inicial: Seccion,
    pub barra_colapsada: bool,
    pub fecha: Fecha,
    pub numero: Numero,
    pub moneda: Option<String>,
}

impl Preferencias {
    pub fn desde_config(config: &Configuracion, monedas: &[String]) -> Self {
        let bordes = match config.apariencia.estilo_bordes {
            EstiloBordes::Cuadrado => Bordes::Cuadrado,
            EstiloBordes::Estandar => Bordes::Estandar,
            EstiloBordes::Redondeado => Bordes::Redondeado,
        };
        let tamano_px = match config.apariencia.tamano_fuente {
            TamanoFuente::Pequeno => 14,
            TamanoFuente::Normal => 16,
            TamanoFuente::Grande => 18,
        };

        Self {
            tema: config.apariencia.tema.clone(),
            bordes,
            fuente_ui: config.apariencia.fuente_ui.clone(),
            fuente_mono: config.apariencia.fuente_mono.clone(),
            tamano_px,
            vista_inicial: Seccion::Resumen,
            barra_colapsada: config.apariencia.sidebar_colapsada_inicio,
            fecha: Fecha::Iso,
            numero: Numero::PuntoDecimal,
            moneda: config
                .formato
                .moneda_predeterminada
                .clone()
                .or_else(|| monedas.first().cloned()),
        }
    }

    pub fn a_apariencia(&self) -> AparienciaConfig {
        let estilo_bordes = match self.bordes {
            Bordes::Cuadrado => EstiloBordes::Cuadrado,
            Bordes::Estandar => EstiloBordes::Estandar,
            Bordes::Redondeado => EstiloBordes::Redondeado,
        };
        let tamano_fuente = match self.tamano_px {
            14 => TamanoFuente::Pequeno,
            18 => TamanoFuente::Grande,
            _ => TamanoFuente::Normal,
        };

        AparienciaConfig {
            tema: self.tema.clone(),
            fuente_ui: self.fuente_ui.clone(),
            fuente_mono: self.fuente_mono.clone(),
            tamano_fuente,
            estilo_bordes,
            sidebar_colapsada_inicio: self.barra_colapsada,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bordes {
    Cuadrado,
    Estandar,
    Redondeado,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fecha {
    Iso,
    Latam,
    Usa,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Numero {
    PuntoDecimal,
    ComaDecimal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_monedas_no_se_inventa_un_codigo() {
        let cfg = Configuracion::default();
        let preferencias = Preferencias::desde_config(&cfg, &[]);
        assert_eq!(preferencias.tema, cfg.apariencia.tema);
        assert_eq!(preferencias.moneda, None);
    }

    #[test]
    fn respeta_el_tema_y_el_orden_del_catalogo() {
        let mut cfg = Configuracion::default();
        cfg.apariencia.tema = "Neon".to_string();
        let preferencias = Preferencias::desde_config(&cfg, &["USD".into(), "EUR".into()]);
        assert_eq!(preferencias.tema, "Neon");
        assert_eq!(preferencias.moneda.as_deref(), Some("USD"));
    }
}
