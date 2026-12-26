use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::h_flex;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;

use super::ventana::{ContenidoModal, Modal, notificar_en_ventana};

/// Contrato común para cualquier formulario renderizado dentro de una ventana modal.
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
    ventana_padre: AnyWindowHandle,
    cx: &mut App,
) -> bool {
    match form.update(cx, |f, cx| f.guardar(cx)) {
        Ok(msg) => {
            notificar_en_ventana(ventana_padre, Notification::success(msg), cx);
            true
        }
        Err(err) => {
            form.update(cx, |f, cx| f.establecer_error(Some(err), cx));
            false
        }
    }
}

/// Abre una ventana modal nativa estándar con botones Cancelar / Guardar para cualquier `FormularioDialog`.
pub fn abrir_dialog_formulario<F: FormularioDialog>(
    titulo: impl Into<SharedString>,
    ancho: Rems,
    alto: Rems,
    accion: &'static str,
    construir_form: impl FnOnce(&mut Window, &mut App) -> Entity<F> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let ventana_padre = window.window_handle();

    Modal::en_rems(titulo, ancho, alto, window)
        .tamano_min(size(px(320.), px(220.)))
        .abrir(
            window,
            move |modal_window, cx| {
                let form = construir_form(modal_window, cx);
                let form_cuerpo = form.clone();
                let form_click = form.clone();
                let form_ok = form;

                ContenidoModal::new(move |_, _| form_cuerpo.clone().into_any_element())
                    .on_ok(move |_, cx| confirmar_formulario(&form_ok, ventana_padre, cx))
                    .pie(move |cierre, _, _| {
                        let form_click = form_click.clone();
                        let cierre_cancelar = cierre.clone();
                        let cierre_guardar = cierre.clone();
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("dialog-form-cancelar")
                                    .outline()
                                    .etiqueta("Cancelar")
                                    .on_click(move |_, window, cx| {
                                        cierre_cancelar.cerrar(window, cx);
                                    }),
                            )
                            .child(
                                Button::new("dialog-form-guardar")
                                    .debug_selector(|| "dialog-form-guardar".into())
                                    .primary()
                                    .etiqueta(accion)
                                    .on_click(move |_, window, cx| {
                                        if confirmar_formulario(&form_click, ventana_padre, cx) {
                                            cierre_guardar.cerrar(window, cx);
                                        }
                                    }),
                            )
                            .into_any_element()
                    })
            },
            cx,
        );
}
