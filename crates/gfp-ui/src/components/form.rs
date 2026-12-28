use gfp_dominio::entidades::{DireccionFlujo, EstadoTransaccion};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Selectable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
use crate::components::escala::{altura_maxima_menu, rem_seguro};

/// La selección se identifica por su valor, no por el texto visible.
pub fn desplegable<T: 'static, V: Clone + PartialEq + 'static>(
    id: &'static str,
    opciones: Vec<(V, String)>,
    seleccionado: V,
    elegir: fn(&mut T, V),
    cx: &Context<T>,
) -> impl IntoElement + use<T, V> {
    desplegable_interno(id, "Seleccionar…", opciones, Some(seleccionado), elegir, cx)
}

/// Desplegable que admite estado vacío inicial con placeholder atenuado hasta que el usuario elija.
pub fn desplegable_opcional<T: 'static, V: Clone + PartialEq + 'static>(
    id: &'static str,
    placeholder: &'static str,
    opciones: Vec<(V, String)>,
    seleccionado: Option<V>,
    elegir: fn(&mut T, V),
    cx: &Context<T>,
) -> impl IntoElement + use<T, V> {
    desplegable_interno(id, placeholder, opciones, seleccionado, elegir, cx)
}

fn desplegable_interno<T: 'static, V: Clone + PartialEq + 'static>(
    id: &'static str,
    placeholder: &'static str,
    opciones: Vec<(V, String)>,
    seleccionado: Option<V>,
    elegir: fn(&mut T, V),
    cx: &Context<T>,
) -> impl IntoElement + use<T, V> {
    use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
    let coincidencia = seleccionado.as_ref().and_then(|sel| {
        opciones
            .iter()
            .find(|(valor, _)| valor == sel)
            .map(|(_, nombre)| nombre.clone())
    });
    let vacio = coincidencia.is_none();
    let etiqueta = coincidencia.unwrap_or_else(|| placeholder.into());
    let vista = cx.weak_entity();
    Button::new(id)
        .outline()
        .w_full()
        .when(vacio, |b| b.text_color(cx.theme().muted_foreground))
        .when(!vacio, |b| b.tooltip(etiqueta.clone()))
        .etiqueta(etiqueta)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, window, _| {
            let rem = rem_seguro(window.rem_size());
            let disponible = (window.viewport_size().width - px(32.)).max(px(1.));
            let min_w = rems(12.).to_pixels(rem).min(disponible);
            let max_w = rems(21.25).to_pixels(rem).min(disponible).max(min_w);
            let max_h = altura_maxima_menu(window, rems(14.));
            menu = menu.min_w(min_w).max_w(max_w).max_h(max_h).scrollable(true);
            for (valor, nombre) in &opciones {
                let valor = valor.clone();
                let vista = vista.clone();
                menu = menu.item(
                    PopupMenuItem::new(nombre.clone())
                        .checked(seleccionado.as_ref() == Some(&valor))
                        .on_click(move |_, _, cx| {
                            let _ = vista.update(cx, |this, cx| {
                                elegir(this, valor.clone());
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
}

/// Dos controles relacionados con la misma anchura y etiquetas alineadas.
pub fn fila_campos(izquierda: impl IntoElement, derecha: impl IntoElement) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_start()
        .gap_3()
        .child(div().flex_1().min_w_0().child(izquierda))
        .child(div().flex_1().min_w_0().child(derecha))
}

pub fn segmentos(cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap_1()
        .p(px(2.))
        .rounded(cx.theme().radius)
        .bg(cx.theme().secondary)
}

/// Campo de formulario con etiqueta superior consistente.
pub fn form_field(
    etiqueta: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_medium()
                .text_color(theme.foreground)
                .child(etiqueta.into()),
        )
        .child(control)
}

/// Banner inline reutilizable para mostrar mensajes de error.
pub fn error_banner(mensaje: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .debug_selector(|| "error-banner".into())
        .bg(theme.danger.opacity(0.08))
        .px_3()
        .py_2()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.danger)
        .text_sm()
        .text_color(theme.danger)
        .child(mensaje.into())
}

/// El acento primario queda reservado para confirmar el formulario.
pub fn toggle_button(
    id: impl Into<ElementId>,
    etiqueta: impl Into<SharedString>,
    icono: Option<IconName>,
    seleccionado: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .ghost()
        .selected(seleccionado)
        .compact()
        .when_some(icono, |b, ic| b.icon(ic))
        .etiqueta(etiqueta)
        .on_click(on_click)
}

fn variante_toggle_color(base: Hsla, seleccionado: bool, cx: &App) -> ButtonCustomVariant {
    let theme = cx.theme();
    let fondo_activo = if theme.is_dark() {
        base.opacity(0.18)
    } else {
        base.opacity(0.14)
    };

    if seleccionado {
        let fondo_hover = if theme.is_dark() {
            base.opacity(0.24)
        } else {
            base.opacity(0.20)
        };
        ButtonCustomVariant::new(cx)
            .color(base)
            .foreground(base)
            .hover(fondo_hover)
            .hover_foreground(base)
            .active(fondo_activo)
    } else {
        ButtonCustomVariant::new(cx)
            .color(theme.transparent)
            .foreground(theme.muted_foreground)
            .hover(base.opacity(0.10))
            .hover_foreground(base)
            .active(fondo_activo)
    }
}

fn variante_toggle_flujo(
    flujo: DireccionFlujo,
    seleccionado: bool,
    cx: &App,
) -> ButtonCustomVariant {
    let theme = cx.theme();
    let base = match flujo {
        DireccionFlujo::Salida => theme.danger,
        DireccionFlujo::Entrada => theme.success,
    };
    variante_toggle_color(base, seleccionado, cx)
}

fn variante_toggle_estado(
    estado: EstadoTransaccion,
    seleccionado: bool,
    cx: &App,
) -> ButtonCustomVariant {
    let theme = cx.theme();
    let base = match estado {
        EstadoTransaccion::Completado => theme.success,
        EstadoTransaccion::Pendiente => theme.warning,
    };
    variante_toggle_color(base, seleccionado, cx)
}

fn toggle_semantico(
    id: impl Into<ElementId>,
    etiqueta: impl Into<SharedString>,
    icono: Option<IconName>,
    variante: ButtonCustomVariant,
    seleccionado: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .outline()
        .custom(variante)
        .selected(seleccionado)
        .compact()
        .when(seleccionado, |b| b.font_semibold())
        .when_some(icono, |b, ic| b.icon(ic))
        .etiqueta(etiqueta)
        .on_click(on_click)
}

/// Botón segmentado con semántica visual de flujo (`Gasto` en peligro, `Ingreso` en éxito).
pub fn toggle_flujo(
    id: impl Into<ElementId>,
    etiqueta: impl Into<SharedString>,
    icono: Option<IconName>,
    flujo: DireccionFlujo,
    seleccionado: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let variante = variante_toggle_flujo(flujo, seleccionado, cx);
    toggle_semantico(id, etiqueta, icono, variante, seleccionado, on_click)
}

/// Botón segmentado con semántica visual de estado (`Completado` en éxito, `Pendiente` en aviso).
pub fn toggle_estado(
    id: impl Into<ElementId>,
    etiqueta: impl Into<SharedString>,
    icono: Option<IconName>,
    estado: EstadoTransaccion,
    seleccionado: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let variante = variante_toggle_estado(estado, seleccionado, cx);
    toggle_semantico(id, etiqueta, icono, variante, seleccionado, on_click)
}

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{DireccionFlujo, EstadoTransaccion};

    use super::{variante_toggle_estado, variante_toggle_flujo};

    #[gpui_kit::test]
    fn variante_toggle_flujo_distingue_gasto_ingreso_y_seleccion(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        cx.read(|cx| {
            let gasto_activo = variante_toggle_flujo(DireccionFlujo::Salida, true, cx);
            let ingreso_activo = variante_toggle_flujo(DireccionFlujo::Entrada, true, cx);
            let gasto_inactivo = variante_toggle_flujo(DireccionFlujo::Salida, false, cx);
            let ingreso_inactivo = variante_toggle_flujo(DireccionFlujo::Entrada, false, cx);

            assert_ne!(gasto_activo, ingreso_activo);
            assert_ne!(gasto_activo, gasto_inactivo);
            assert_ne!(ingreso_activo, ingreso_inactivo);
            assert_ne!(gasto_inactivo, ingreso_inactivo);
        });
    }

    #[gpui_kit::test]
    fn variante_toggle_estado_distingue_completado_pendiente_y_seleccion(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        cx.read(|cx| {
            let comp_activo = variante_toggle_estado(EstadoTransaccion::Completado, true, cx);
            let pend_activo = variante_toggle_estado(EstadoTransaccion::Pendiente, true, cx);
            let comp_inactivo = variante_toggle_estado(EstadoTransaccion::Completado, false, cx);
            let pend_inactivo = variante_toggle_estado(EstadoTransaccion::Pendiente, false, cx);

            assert_ne!(comp_activo, pend_activo);
            assert_ne!(comp_activo, comp_inactivo);
            assert_ne!(pend_activo, pend_inactivo);
            assert_ne!(comp_inactivo, pend_inactivo);
        });
    }
}
