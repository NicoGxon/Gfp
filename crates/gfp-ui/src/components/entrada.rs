use gpui_kit::component::Size;
use gpui_kit::component::input::Input;
use gpui_kit::{App, IntoElement, ParentElement, Pixels, Styled, Window, div};

use crate::apariencia;
use crate::components::escala::rem_seguro;

/// Extensión de `Input` para centrar verticalmente el texto de campos de una línea
/// según las métricas reales (`ascent`, `descent`, `cap_height`) de la fuente UI.
pub trait InputOpticoExt: Sized {
    /// Aplica centrado vertical óptico para un `Input` de tamaño `Medium` (predeterminado).
    fn centrado_optico(self, window: &Window, cx: &App) -> Self {
        self.centrado_optico_con_tamano(Size::Medium, window, cx)
    }

    /// Aplica centrado vertical óptico ajustado al tamaño del `Input` (`XSmall`, `Small`,
    /// `Medium`, `Large` o personalizado).
    fn centrado_optico_con_tamano(self, tamano: Size, window: &Window, cx: &App) -> Self;

    /// Adjunta un sufijo (p. ej. icono/botón) compensando el desplazamiento aplicado por
    /// [`Self::centrado_optico`] para mantener el sufijo centrado en el marco del `Input`.
    fn sufijo_centrado(self, sufijo: impl IntoElement, window: &Window, cx: &App) -> Self {
        self.sufijo_centrado_con_tamano(sufijo, Size::Medium, window, cx)
    }

    /// Igual que [`Self::sufijo_centrado`] para un tamaño explícito de `Input`.
    fn sufijo_centrado_con_tamano(
        self,
        sufijo: impl IntoElement,
        tamano: Size,
        window: &Window,
        cx: &App,
    ) -> Self;
}

impl InputOpticoExt for Input {
    fn centrado_optico_con_tamano(self, tamano: Size, window: &Window, cx: &App) -> Self {
        let desplazamiento = desplazamiento_optico_input(tamano, window, cx);
        if desplazamiento <= Pixels::ZERO {
            return self;
        }
        let (pt, pb) = paddings_verticales(tamano.input_py(), desplazamiento);
        self.pt(pt).pb(pb)
    }

    fn sufijo_centrado_con_tamano(
        self,
        sufijo: impl IntoElement,
        tamano: Size,
        window: &Window,
        cx: &App,
    ) -> Self {
        let desplazamiento = desplazamiento_optico_input(tamano, window, cx);
        if desplazamiento <= Pixels::ZERO {
            self.suffix(sufijo)
        } else {
            self.suffix(div().relative().top(-desplazamiento).child(sufijo))
        }
    }
}

/// Equivale a `StyleSized::input_text_size` en `gpui-component`.
fn tamano_texto_input_px(tamano: Size, rem_px: f32) -> f32 {
    match tamano {
        Size::XSmall => 0.75 * rem_px,
        Size::Small | Size::Medium => 0.875 * rem_px,
        Size::Large => rem_px,
        Size::Size(valor) => f32::from(valor) * 0.875,
    }
}

fn desplazamiento_optico_input(tamano: Size, window: &Window, cx: &App) -> Pixels {
    let rem = f32::from(rem_seguro(window.rem_size()));
    apariencia::desplazamiento_optico_px(
        apariencia::desplazamiento_optico_em(cx),
        tamano_texto_input_px(tamano, rem),
    )
}

/// Calcula `(padding_top, padding_bottom)` para desplazar `+desplazamiento` el eje vertical
/// de un contenedor flex con `items_center` sin alterar su altura fija.
fn paddings_verticales(py_base: Pixels, desplazamiento: Pixels) -> (Pixels, Pixels) {
    let pb = (py_base - desplazamiento).max(Pixels::ZERO);
    let pt = pb + desplazamiento * 2.0;
    (pt, pb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn escala_y_paddings_mantienen_desplazamiento_exacto_en_todos_los_tamanos() {
        assert!((tamano_texto_input_px(Size::XSmall, 16.0) - 12.0).abs() < 1e-4);
        assert!((tamano_texto_input_px(Size::Small, 16.0) - 14.0).abs() < 1e-4);
        assert!((tamano_texto_input_px(Size::Medium, 17.0) - 14.875).abs() < 1e-4);
        assert!((tamano_texto_input_px(Size::Large, 16.0) - 16.0).abs() < 1e-4);
        assert!((tamano_texto_input_px(Size::Size(px(20.0)), 16.0) - 17.5).abs() < 1e-4);

        // Medium (py = 8 px) con URW Gothic a 17 px (~1.94 px) -> conserva suma 16 px y desplaza +1.94 px.
        let d = apariencia::desplazamiento_optico_px(0.1305, tamano_texto_input_px(Size::Medium, 17.0));
        let (pt, pb) = paddings_verticales(Size::Medium.input_py(), d);
        assert!((f32::from(pt + pb) - 16.0).abs() < 1e-4);
        assert!((f32::from(pt - pb) / 2.0 - f32::from(d)).abs() < 1e-4);

        // Cuando el desplazamiento supera `py_base` (XSmall: py = 0), pb queda en 0 y pt = 2*d.
        let (pt_xs, pb_xs) = paddings_verticales(Size::XSmall.input_py(), px(1.5));
        assert_eq!(pb_xs, px(0.0));
        assert_eq!(pt_xs, px(3.0));
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn input_desplaza_texto_sin_alterar_altura_ni_desplazar_sufijo(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::component::input::{Input, InputState};
        use gpui_kit::component::theme::Theme;
        use gpui_kit::{
            AppContext, Context, Entity, InteractiveElement, Render, VisualContext, size,
        };

        use crate::test_support::dibujar;

        struct VistaPrueba {
            entrada: Entity<InputState>,
        }

        impl Render for VistaPrueba {
            fn render(
                &mut self,
                window: &mut Window,
                cx: &mut Context<Self>,
            ) -> impl IntoElement {
                div().w(px(320.)).child(
                    div().debug_selector(|| "input-marco".into()).child(
                        Input::new(&self.entrada)
                            .centrado_optico(window, cx)
                            .sufijo_centrado(
                                div()
                                    .debug_selector(|| "input-sufijo".into())
                                    .size(px(14.)),
                                window,
                                cx,
                            ),
                    ),
                )
            }
        }

        cx.update(|cx| {
            gpui_kit::init(cx);
            Theme::update(cx, |tema| tema.font_size = px(17.));
        });

        let (vista, cx) = cx.add_window_view(|window, cx| {
            let entrada = cx.new(|cx| InputState::new(window, cx).placeholder("Ej. Descripción"));
            VistaPrueba { entrada }
        });
        cx.simulate_window_resize(cx.window_handle(), size(px(360.), px(120.)));

        let medir = |cx: &mut gpui_kit::VisualTestContext, offset_em: f32| {
            cx.update(|window, cx| {
                apariencia::establecer_desplazamiento_optico_prueba(offset_em, cx);
                window.set_rem_size(px(17.));
                vista.update(cx, |_, cx| cx.notify());
            });
            dibujar(cx);
            let marco = cx.debug_bounds("input-marco").expect("input-marco");
            let sufijo = cx.debug_bounds("input-sufijo").expect("input-sufijo");
            let texto = vista.read_with(cx, |v, cx| {
                v.entrada
                    .read(cx)
                    .text_bounds()
                    .expect("text_bounds debe haberse calculado tras dibujar")
            });
            (marco, texto, sufijo)
        };

        let (marco_base, texto_base, sufijo_base) = medir(cx, 0.0);
        let (marco_ajustado, texto_ajustado, sufijo_ajustado) = medir(cx, 0.1305);

        assert_eq!(marco_base.size.height, marco_ajustado.size.height);

        let esperado = 0.1305 * 0.875 * 17.0;
        let delta_texto = f32::from(texto_ajustado.origin.y - texto_base.origin.y);
        assert!(
            (delta_texto - esperado).abs() < 0.35,
            "esperado desplazamiento de texto ~{esperado:.2} px, obtuvo {delta_texto:.2} px"
        );

        let delta_sufijo = f32::from(sufijo_ajustado.origin.y - sufijo_base.origin.y);
        assert!(
            delta_sufijo.abs() < 0.35,
            "el sufijo compensado no debe desplazarse (delta={delta_sufijo:.2} px)"
        );
    }
}
