use gpui_kit::component::Size;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, IntoElement, ParentElement, Pixels, RenderOnce, SharedString, Styled, Window, div, px,
};

use crate::apariencia;
use crate::components::escala::rem_seguro;

/// Extensión de `Button` para renderizar etiquetas con centrado vertical óptico
/// basado en las métricas reales (`ascent`, `descent`, `cap_height`) de la fuente UI.
pub trait ButtonEtiquetaExt: Sized {
    /// Asigna la etiqueta visible y accesible del botón para tamaños `Small` o `Medium`.
    fn etiqueta(self, texto: impl Into<SharedString>) -> Self {
        self.etiqueta_con_tamano(texto, Size::Medium)
    }

    /// Igual que [`Self::etiqueta`], ajustando la escala al tamaño del botón (`XSmall`,
    /// `Small`, `Medium` o `Large`).
    fn etiqueta_con_tamano(self, texto: impl Into<SharedString>, tamano: Size) -> Self;
}

impl ButtonEtiquetaExt for Button {
    fn etiqueta_con_tamano(self, texto: impl Into<SharedString>, tamano: Size) -> Self {
        let texto = texto.into();
        self.accessibility_label(texto.clone())
            .child(EtiquetaBoton {
                texto,
                escala_rem: escala_rem_boton(tamano),
            })
    }
}

#[derive(IntoElement)]
struct EtiquetaBoton {
    texto: SharedString,
    escala_rem: f32,
}

impl RenderOnce for EtiquetaBoton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rem = f32::from(rem_seguro(window.rem_size()));
        let desplazamiento = desplazamiento_en_pixeles(
            apariencia::desplazamiento_optico_em(cx),
            self.escala_rem,
            rem,
        );

        #[cfg(not(test))]
        let etiqueta = div()
            .min_w_0()
            .whitespace_nowrap()
            .text_ellipsis()
            .when(desplazamiento > Pixels::ZERO, |el| {
                el.relative().top(desplazamiento)
            })
            .child(self.texto);
        #[cfg(test)]
        let etiqueta = {
            use gpui_kit::InteractiveElement;
            div()
                .debug_selector(|| "etiqueta-boton".into())
                .min_w_0()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(desplazamiento > Pixels::ZERO, |el| {
                    el.relative().top(desplazamiento)
                })
                .child(self.texto)
        };
        etiqueta
    }
}

/// Equivale a `StyleSized::button_text_size` en `gpui-component`.
fn escala_rem_boton(tamano: Size) -> f32 {
    match tamano {
        Size::XSmall => 0.75,
        Size::Small | Size::Medium => 0.875,
        Size::Large | Size::Size(_) => 1.0,
    }
}

fn desplazamiento_en_pixeles(desplazamiento_em: f32, escala_rem: f32, rem_px: f32) -> Pixels {
    let valor = desplazamiento_em * escala_rem * rem_px;
    if valor.is_finite() && valor > 0.0 {
        px(valor)
    } else {
        Pixels::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escala_y_desplazamiento_en_pixeles_coinciden_con_tamanos_de_boton() {
        assert_eq!(escala_rem_boton(Size::XSmall), 0.75);
        assert_eq!(escala_rem_boton(Size::Small), 0.875);
        assert_eq!(escala_rem_boton(Size::Medium), 0.875);
        assert_eq!(escala_rem_boton(Size::Large), 1.0);

        // URW Gothic (+0.1305 em) en botón Medium con fuente de 11 px -> ~1.256 px.
        let px_11 = f32::from(desplazamiento_en_pixeles(0.1305, 0.875, 11.0));
        assert!((px_11 - 1.2560625).abs() < 1e-4);

        // Fuentes ya centradas (0 em) o entradas inválidas no desplazan el texto.
        assert_eq!(desplazamiento_en_pixeles(0.0, 0.875, 11.0), Pixels::ZERO);
        assert_eq!(desplazamiento_en_pixeles(-0.03, 0.875, 11.0), Pixels::ZERO);
        assert_eq!(
            desplazamiento_en_pixeles(f32::NAN, 0.875, 11.0),
            Pixels::ZERO
        );
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn etiqueta_desplaza_texto_sin_alterar_altura_del_boton(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::component::theme::Theme;
        use gpui_kit::{Context, InteractiveElement, Render, VisualContext, size};

        use crate::test_support::dibujar;

        struct VistaPrueba;
        impl Render for VistaPrueba {
            fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
                div().child(
                    Button::new("btn-prueba")
                        .debug_selector(|| "btn-prueba".into())
                        .etiqueta("Recargar"),
                )
            }
        }

        cx.update(|cx| {
            gpui_kit::init(cx);
            Theme::update(cx, |tema| tema.font_size = px(11.));
        });

        let (vista, cx) = cx.add_window_view(|_, _| VistaPrueba);
        cx.simulate_window_resize(cx.window_handle(), size(px(320.), px(120.)));

        let medir = |cx: &mut gpui_kit::VisualTestContext, offset_em: f32| {
            cx.update(|window, cx| {
                apariencia::establecer_desplazamiento_optico_prueba(offset_em, cx);
                window.set_rem_size(px(11.));
                vista.update(cx, |_, cx| cx.notify());
            });
            dibujar(cx);
            let boton = cx.debug_bounds("btn-prueba").expect("btn-prueba");
            let texto = cx.debug_bounds("etiqueta-boton").expect("etiqueta-boton");
            (boton, texto)
        };

        let (boton_base, texto_base) = medir(cx, 0.0);
        let (boton_ajustado, texto_ajustado) = medir(cx, 0.1305);

        assert_eq!(boton_base.size.height, boton_ajustado.size.height);
        let delta_y = f32::from(texto_ajustado.origin.y - texto_base.origin.y);
        assert!(
            (delta_y - 1.256).abs() < 0.25,
            "esperado desplazamiento ~1.26 px, obtuvo {delta_y} px"
        );
    }
}
