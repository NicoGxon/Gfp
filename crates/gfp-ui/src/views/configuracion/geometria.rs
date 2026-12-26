use std::ops::Range;

use gpui_kit::{Pixels, Rems, Size, Window, px, rems, size};

use crate::components::escala::{acotar_seguro, limite_en_viewport, rem_seguro};
use crate::components::title_bar::altura_barra_titulo;

/// Única fuente de verdad para las dimensiones de la ventana nativa de Configuración.
#[derive(Debug, Clone)]
pub(super) struct GeometriaConfiguracion {
    pub sidebar_ancho: Pixels,
    pub sidebar_rango: Range<Pixels>,
    pub max_ancho_selector: Pixels,
}

impl GeometriaConfiguracion {
    const ANCHO_VENTANA_REMS: Rems = rems(57.);
    const ALTO_CONTENIDO_REMS: Rems = rems(38.);
    const SIDEBAR_IDEAL_REMS: Rems = rems(13.5);
    const SIDEBAR_MIN_REMS: Rems = rems(11.);
    const SIDEBAR_MAX_REMS: Rems = rems(18.75);
    const SELECTOR_MAX_REMS: Rems = rems(16.);

    /// Tamaño ideal inicial de la ventana nativa de Configuración escalado al `rem` activo.
    /// `Modal::abrir` se encarga de acotarlo al área visible de la pantalla.
    pub fn tamano_ventana(rem: Pixels) -> Size<Pixels> {
        let rem = rem_seguro(rem);
        let ancho = Self::ANCHO_VENTANA_REMS.to_pixels(rem);
        let alto = Self::ALTO_CONTENIDO_REMS.to_pixels(rem).max(px(360.))
            + altura_barra_titulo(rem);
        size(ancho, alto)
    }

    pub fn desde_ventana(window: &Window) -> Self {
        Self::calcular(window.viewport_size().width, window.rem_size())
    }

    pub fn calcular(ancho_ventana: Pixels, rem: Pixels) -> Self {
        let rem = rem_seguro(rem);
        let ancho = ancho_ventana.max(px(0.));

        let tope_sidebar_max = limite_en_viewport(ancho, 0.38, px(140.));
        let sidebar_max = Self::SIDEBAR_MAX_REMS
            .to_pixels(rem)
            .min(tope_sidebar_max)
            .max(px(1.));

        let tope_sidebar_min = limite_en_viewport(ancho, 0.28, px(120.));
        let sidebar_min = Self::SIDEBAR_MIN_REMS
            .to_pixels(rem)
            .min(tope_sidebar_min)
            .min(sidebar_max)
            .max(px(0.));

        let sidebar_ancho = acotar_seguro(
            Self::SIDEBAR_IDEAL_REMS.to_pixels(rem),
            sidebar_min,
            sidebar_max,
        );

        let panel_derecho = (ancho - sidebar_ancho - rem * 4.).max(px(0.));
        let max_ancho_selector = (panel_derecho * 0.38)
            .min(Self::SELECTOR_MAX_REMS.to_pixels(rem))
            .max(px(1.));

        Self {
            sidebar_ancho,
            sidebar_rango: sidebar_min..sidebar_max,
            max_ancho_selector,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GeometriaConfiguracion;
    use gpui_kit::{px, size};

    #[test]
    fn mantiene_proporciones_estandar_a_16px() {
        assert_eq!(
            GeometriaConfiguracion::tamano_ventana(px(16.)),
            size(px(912.), px(644.))
        );
        let g = GeometriaConfiguracion::calcular(px(912.), px(16.));
        assert_eq!(g.sidebar_ancho, px(216.));
        assert_eq!(g.sidebar_rango, px(176.)..px(300.));
        assert!(g.max_ancho_selector <= px(256.));
    }

    #[test]
    fn nunca_entra_en_panico_ni_desborda_en_viewports_extremos() {
        for (w, rem) in [
            (0., 16.),
            (240., 32.),
            (560., 24.),
            (912., 8.),
            (912., 32.),
            (1920., 32.),
            (912., 0.),
            (912., f32::NAN),
        ] {
            let tam = GeometriaConfiguracion::tamano_ventana(px(rem));
            assert!(tam.width > px(0.) && tam.height > px(0.));

            let g = GeometriaConfiguracion::calcular(px(w), px(rem));
            assert!(g.sidebar_rango.start <= g.sidebar_rango.end);
            assert!(g.sidebar_ancho >= g.sidebar_rango.start);
            assert!(g.sidebar_ancho <= g.sidebar_rango.end);
            assert!(g.max_ancho_selector > px(0.));
        }
    }
}
