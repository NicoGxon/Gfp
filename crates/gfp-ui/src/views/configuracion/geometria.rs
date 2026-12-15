use std::ops::Range;

use gpui_kit::{Pixels, Rems, Size, Window, px, rems};

use crate::components::escala::{acotar_seguro, limite_en_viewport, rem_seguro};

/// Única fuente de verdad para las dimensiones del diálogo de Configuración.
#[derive(Debug, Clone)]
pub(super) struct GeometriaConfiguracion {
    pub ancho_dialogo: Pixels,
    pub alto_panel: Pixels,
    pub sidebar_ancho: Pixels,
    pub sidebar_rango: Range<Pixels>,
    pub max_ancho_selector: Pixels,
}

impl GeometriaConfiguracion {
    const ANCHO_DIALOGO_REMS: Rems = rems(57.);
    const ALTO_IDEAL_REMS: Rems = rems(38.);
    const SIDEBAR_IDEAL_REMS: Rems = rems(13.5);
    const SIDEBAR_MIN_REMS: Rems = rems(11.);
    const SIDEBAR_MAX_REMS: Rems = rems(18.75);
    const SELECTOR_MAX_REMS: Rems = rems(16.);

    pub fn desde_ventana(window: &Window) -> Self {
        Self::calcular(window.viewport_size(), window.rem_size())
    }

    pub fn calcular(viewport: Size<Pixels>, rem: Pixels) -> Self {
        let rem = rem_seguro(rem);
        let viewport_w = viewport.width.max(px(0.));
        let viewport_h = viewport.height.max(px(0.));

        let ancho_dialogo = Self::ANCHO_DIALOGO_REMS.to_pixels(rem);
        let ancho_efectivo = ancho_dialogo.min((viewport_w - rem * 3.).max(px(0.)));

        let tope_sidebar_max = limite_en_viewport(ancho_efectivo, 0.38, px(140.));
        let sidebar_max = Self::SIDEBAR_MAX_REMS
            .to_pixels(rem)
            .min(tope_sidebar_max)
            .max(px(1.));

        let tope_sidebar_min = limite_en_viewport(ancho_efectivo, 0.28, px(120.));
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

        // Reserva espacio proporcional para título, pie y márgenes del diálogo.
        let reserva_vertical = px(72.) + rem * 7.5;
        let alto_disponible = (viewport_h - reserva_vertical).max(viewport_h.min(px(180.)));
        let alto_ideal = Self::ALTO_IDEAL_REMS.to_pixels(rem).max(px(360.));
        let alto_panel = alto_disponible.min(alto_ideal).max(px(1.));

        let panel_derecho = (ancho_efectivo - sidebar_ancho - rem * 4.).max(px(0.));
        let max_ancho_selector = (panel_derecho * 0.38)
            .min(Self::SELECTOR_MAX_REMS.to_pixels(rem))
            .max(px(1.));

        Self {
            ancho_dialogo,
            alto_panel,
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
        let g = GeometriaConfiguracion::calcular(size(px(1120.), px(720.)), px(16.));
        assert_eq!(g.ancho_dialogo, px(912.));
        assert_eq!(g.sidebar_ancho, px(216.));
        assert_eq!(g.sidebar_rango, px(176.)..px(300.));
        assert!(g.alto_panel <= px(528.));
        assert!(g.max_ancho_selector <= px(256.));
    }

    #[test]
    fn nunca_entra_en_panico_ni_desborda_en_viewports_extremos() {
        for (w, h, rem) in [
            (0., 0., 16.),
            (240., 200., 32.),
            (800., 600., 24.),
            (1120., 720., 8.),
            (1120., 720., 32.),
            (1920., 1080., 32.),
            (1120., 720., 0.),
            (1120., 720., f32::NAN),
        ] {
            let g = GeometriaConfiguracion::calcular(size(px(w), px(h)), px(rem));
            assert!(g.sidebar_rango.start <= g.sidebar_rango.end);
            assert!(g.sidebar_ancho >= g.sidebar_rango.start);
            assert!(g.sidebar_ancho <= g.sidebar_rango.end);
            assert!(g.alto_panel > px(0.));
            assert!(g.max_ancho_selector > px(0.));
        }
    }
}
