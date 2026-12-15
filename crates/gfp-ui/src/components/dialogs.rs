use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{WindowExt, h_flex};
use gpui_kit::*;

use crate::components::escala::rem_seguro;

/// Anchos semánticos reutilizables para diálogos en unidades `rem`.
pub const ANCHO_COMPACTO: Rems = rems(26.25);
pub const ANCHO_DETALLE: Rems = rems(28.75);
pub const ANCHO_FORMULARIO: Rems = rems(32.5);

/// Contrato común para cualquier formulario renderizado dentro de un `Dialog`.
/// Encapsula la lectura de inputs, validación y persistencia en `AppStore`.
pub trait FormularioDialog: Render + 'static {
    /// Valida y guarda los datos del formulario.
    /// Devuelve `Ok(mensaje_exito)` o `Err(mensaje_error)`.
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String>;

    /// Actualiza el mensaje de error inline del formulario.
    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>);
}

/// Abre un `Dialog` estándar con botones Cancelar / Guardar para cualquier `FormularioDialog`.
pub fn abrir_dialog_formulario<F: FormularioDialog>(
    titulo: impl Into<SharedString>,
    ancho: Rems,
    accion: &'static str,
    form: Entity<F>,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = titulo.into();

    window.open_dialog(cx, move |dialog, window, _cx| {
        let form_ok = form.clone();
        let ancho_px = ancho.to_pixels(rem_seguro(window.rem_size()));

        dialog
            .title(titulo.clone())
            .centered()
            .w(ancho_px)
            .child(form.clone())
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dialog-form-cancelar")
                            .outline()
                            .label("Cancelar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("dialog-form-guardar")
                            .primary()
                            .label(accion)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(
                                    Box::new(gpui_kit::component::dialog::Confirm {
                                        secondary: false,
                                    }),
                                    cx,
                                );
                            }),
                    ),
            )
            .on_ok(
                move |_, window, cx| match form_ok.update(cx, |f, cx| f.guardar(cx)) {
                    Ok(msg) => {
                        window.push_notification(Notification::success(msg), cx);
                        true
                    }
                    Err(err) => {
                        form_ok.update(cx, |f, cx| f.establecer_error(Some(err), cx));
                        false
                    }
                },
            )
    });
}

/// Abre un `Dialog` de confirmación destructiva (ej. eliminar un registro).
pub fn abrir_dialog_confirmar(
    titulo: impl Into<SharedString>,
    mensaje: impl Into<SharedString>,
    texto_confirmar: impl Into<SharedString>,
    on_confirm: impl Fn(&mut Window, &mut App) -> Result<String, String> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = titulo.into();
    let mensaje = mensaje.into();
    let texto_confirmar = texto_confirmar.into();
    let on_confirm = Rc::new(on_confirm);

    window.open_dialog(cx, move |dialog, window, _cx| {
        let on_confirm = Rc::clone(&on_confirm);

        dialog
            .title(titulo.clone())
            .centered()
            .w(ANCHO_COMPACTO.to_pixels(rem_seguro(window.rem_size())))
            .child(div().py_2().text_sm().child(mensaje.clone()))
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dialog-confirm-cancelar")
                            .outline()
                            .label("Cancelar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("dialog-confirm-ok")
                            .danger()
                            .label(texto_confirmar.clone())
                            .on_click(move |_, window, cx| {
                                let res = on_confirm(window, cx);
                                window.close_dialog(cx);
                                match res {
                                    Ok(msg) => {
                                        window.push_notification(Notification::success(msg), cx);
                                    }
                                    Err(err) => {
                                        window.push_notification(Notification::error(err), cx);
                                    }
                                }
                            }),
                    ),
            )
    });
}
