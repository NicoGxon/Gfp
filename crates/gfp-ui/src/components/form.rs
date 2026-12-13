use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, StyledExt, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Campo de formulario con etiqueta superior consistente.
pub fn form_field(
    etiqueta: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .gap_2()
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

/// Botón de selección (activo = `primary`, inactivo = `outline`) reutilizable en formularios.
pub fn toggle_button(
    id: impl Into<ElementId>,
    etiqueta: impl Into<SharedString>,
    icono: Option<IconName>,
    seleccionado: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .when(seleccionado, |b| b.primary())
        .when(!seleccionado, |b| b.outline())
        .when_some(icono, |b, ic| b.icon(ic))
        .label(etiqueta)
        .on_click(on_click)
}
