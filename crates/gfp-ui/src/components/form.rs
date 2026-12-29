use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Selectable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
use crate::components::badges::TonoSemantico;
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
        .debug_selector(move || id.into())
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
    let (alfa_activo, alfa_hover) = if theme.is_dark() {
        (0.18, 0.24)
    } else {
        (0.14, 0.20)
    };
    let fondo_activo = base.opacity(alfa_activo);

    if seleccionado {
        ButtonCustomVariant::new(cx)
            .color(base)
            .foreground(base)
            .hover(base.opacity(alfa_hover))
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

/// Botón segmentado con semántica visual según [`TonoSemantico`].
pub fn toggle_semantico(
    id: impl Into<ElementId>,
    etiqueta: impl Into<SharedString>,
    icono: Option<IconName>,
    tono: TonoSemantico,
    seleccionado: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let variante = variante_toggle_color(tono.color(cx), seleccionado, cx);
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

#[cfg(test)]
mod tests {
    use super::variante_toggle_color;
    use crate::components::badges::TonoSemantico;

    #[gpui_kit::test]
    fn variante_toggle_color_distingue_tonos_y_estado_de_seleccion(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        cx.read(|cx| {
            let tonos = [
                TonoSemantico::Exito,
                TonoSemantico::Peligro,
                TonoSemantico::Aviso,
                TonoSemantico::Info,
            ];
            let activos: Vec<_> = tonos
                .iter()
                .map(|t| variante_toggle_color(t.color(cx), true, cx))
                .collect();
            let inactivos: Vec<_> = tonos
                .iter()
                .map(|t| variante_toggle_color(t.color(cx), false, cx))
                .collect();

            for i in 0..tonos.len() {
                assert_ne!(activos[i], inactivos[i]);
                for j in (i + 1)..tonos.len() {
                    assert_ne!(activos[i], activos[j]);
                    assert_ne!(inactivos[i], inactivos[j]);
                }
            }
        });
    }
}
