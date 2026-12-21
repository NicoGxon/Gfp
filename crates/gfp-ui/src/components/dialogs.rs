use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{WindowExt, h_flex};
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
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

fn confirmar_formulario<F: FormularioDialog>(
    form: &Entity<F>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    match form.update(cx, |f, cx| f.guardar(cx)) {
        Ok(msg) => {
            window.push_notification(Notification::success(msg), cx);
            true
        }
        Err(err) => {
            form.update(cx, |f, cx| f.establecer_error(Some(err), cx));
            false
        }
    }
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
        let form_click = form.clone();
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
                            .etiqueta("Cancelar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("dialog-form-guardar")
                            .debug_selector(|| "dialog-form-guardar".into())
                            .primary()
                            .etiqueta(accion)
                            .on_click(move |_, window, cx| {
                                if confirmar_formulario(&form_click, window, cx) {
                                    window.close_dialog(cx);
                                }
                            }),
                    ),
            )
            .on_ok(move |_, window, cx| confirmar_formulario(&form_ok, window, cx))
    });
}

/// Tipo de notificación emitida tras confirmar un diálogo de acción.
pub enum AvisoConfirmacion {
    Exito(String),
    Info(String),
}

/// Estilo visual del botón principal en un diálogo de confirmación.
#[derive(Clone, Copy)]
pub enum EstiloConfirmacion {
    Primario,
    Peligro,
}

/// Abre un `Dialog` de confirmación reutilizable (primario o destructivo).
pub fn abrir_dialog_confirmar_accion(
    titulo: impl Into<SharedString>,
    mensaje: impl Into<SharedString>,
    texto_confirmar: impl Into<SharedString>,
    estilo: EstiloConfirmacion,
    on_confirm: impl Fn(&mut Window, &mut App) -> Result<AvisoConfirmacion, String> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = titulo.into();
    let mensaje = mensaje.into();
    let texto_confirmar = texto_confirmar.into();
    let on_confirm = Rc::new(on_confirm);

    window.open_dialog(cx, move |dialog, window, _cx| {
        let on_confirm = Rc::clone(&on_confirm);
        let boton_confirmar = Button::new("dialog-confirm-ok").etiqueta(texto_confirmar.clone());
        let boton_confirmar = match estilo {
            EstiloConfirmacion::Primario => boton_confirmar.primary(),
            EstiloConfirmacion::Peligro => boton_confirmar.danger(),
        };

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
                            .etiqueta("Cancelar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(boton_confirmar.on_click(move |_, window, cx| {
                        let res = on_confirm(window, cx);
                        window.close_dialog(cx);
                        match res {
                            Ok(AvisoConfirmacion::Exito(msg)) => {
                                window.push_notification(Notification::success(msg), cx);
                            }
                            Ok(AvisoConfirmacion::Info(msg)) => {
                                window.push_notification(Notification::info(msg), cx);
                            }
                            Err(err) => {
                                window.push_notification(Notification::error(err), cx);
                            }
                        }
                    })),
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
    abrir_dialog_confirmar_accion(
        titulo,
        mensaje,
        texto_confirmar,
        EstiloConfirmacion::Peligro,
        move |window, cx| on_confirm(window, cx).map(AvisoConfirmacion::Exito),
        window,
        cx,
    );
}
