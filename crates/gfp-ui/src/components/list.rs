use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// El recorte de GPUI es rectangular: el fondo de una celda de borde
/// necesita su propio radio, descontando el borde exterior de un píxel.
pub fn radio_interior_tabla(cx: &App) -> Pixels {
    (cx.theme().radius_lg - px(1.)).max(px(0.))
}

type RowCallback = Box<dyn Fn(&mut Window, &mut App)>;

/// Contenedor estándar para estados vacíos en listas o secciones.
#[derive(IntoElement)]
pub struct EmptyState {
    mensaje: SharedString,
}

impl EmptyState {
    pub fn new(mensaje: impl Into<SharedString>) -> Self {
        Self {
            mensaje: mensaje.into(),
        }
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .p_6()
            .text_center()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .text_sm()
            .text_color(theme.muted_foreground)
            .child(self.mensaje)
    }
}

/// Botones reutilizables (opcionales) de Editar / Eliminar para filas CRUD.
#[derive(IntoElement)]
pub struct RowActions {
    id_prefix: SharedString,
    key: usize,
    on_edit: Option<RowCallback>,
    on_delete: Option<RowCallback>,
}

impl RowActions {
    pub fn new(id_prefix: impl Into<SharedString>, key: usize) -> Self {
        Self {
            id_prefix: id_prefix.into(),
            key,
            on_edit: None,
            on_delete: None,
        }
    }

    pub fn on_edit(mut self, callback: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_edit = Some(Box::new(callback));
        self
    }

    pub fn on_delete(mut self, callback: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_delete = Some(Box::new(callback));
        self
    }
}

impl RenderOnce for RowActions {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let edit_id = SharedString::from(format!("{}-edit", self.id_prefix));
        let del_id = SharedString::from(format!("{}-del", self.id_prefix));
        let key = self.key;

        h_flex()
            .items_center()
            .gap_1()
            .when_some(self.on_edit, |el, on_edit| {
                el.child(
                    Button::new((edit_id, key))
                        .ghost()
                        .small()
                        .icon(IconName::Pencil)
                        .tooltip("Editar")
                        .on_click(move |_, window, cx| on_edit(window, cx)),
                )
            })
            .when_some(self.on_delete, |el, on_delete| {
                el.child(
                    Button::new((del_id, key))
                        .ghost()
                        .small()
                        .icon(IconName::Trash)
                        .tooltip("Eliminar")
                        .on_click(move |_, window, cx| on_delete(window, cx)),
                )
            })
    }
}
