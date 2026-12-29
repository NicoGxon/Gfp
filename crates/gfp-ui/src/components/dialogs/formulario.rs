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
                                    .debug_selector(|| "dialog-form-cancelar".into())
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext, Context, IntoElement, ParentElement, Render, TestAppContext, VisualContext,
        Window, div,
    };

    use super::{FormularioDialog, confirmar_formulario};
    use crate::components::form::error_banner;
    use crate::test_support::abrir_ventana_prueba;

    struct FormSimulado {
        debe_fallar: Rc<Cell<bool>>,
        guardados: Rc<Cell<u32>>,
        error: Option<String>,
    }

    impl FormularioDialog for FormSimulado {
        fn guardar(&mut self, _cx: &mut Context<Self>) -> Result<String, String> {
            self.guardados.set(self.guardados.get() + 1);
            if self.debe_fallar.get() {
                Err("Dato inválido".into())
            } else {
                Ok("Guardado correcto".into())
            }
        }

        fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
            self.error = error;
            cx.notify();
        }
    }

    impl Render for FormSimulado {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut root = div().child("formulario");
            if let Some(err) = self.error.clone() {
                root = root.child(error_banner(err, cx));
            }
            root
        }
    }

    #[gpui_kit::test]
    fn confirmar_formulario_propaga_error_y_devuelve_true_al_guardar(cx: &mut TestAppContext) {
        let padre = abrir_ventana_prueba(cx);
        let ventana_padre = padre.window_handle();
        let debe_fallar = Rc::new(Cell::new(true));
        let guardados = Rc::new(Cell::new(0u32));

        let form = padre.update(|_, cx| {
            cx.new(|_| FormSimulado {
                debe_fallar: Rc::clone(&debe_fallar),
                guardados: Rc::clone(&guardados),
                error: None,
            })
        });

        // Al fallar devuelve false y establece el error en el formulario.
        let ok_err = padre.update(|_, cx| confirmar_formulario(&form, ventana_padre, cx));
        assert!(!ok_err);
        assert_eq!(guardados.get(), 1);
        assert_eq!(
            form.read_with(padre, |f, _| f.error.clone()).as_deref(),
            Some("Dato inválido")
        );

        // Al corregir devuelve true y envía la notificación a la ventana padre.
        debe_fallar.set(false);
        let ok = padre.update(|_, cx| confirmar_formulario(&form, ventana_padre, cx));
        assert!(ok);
        assert_eq!(guardados.get(), 2);
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn abrir_dialog_formulario_mantiene_modal_ante_error_y_cierra_al_confirmar_o_cancelar(
        cx: &mut TestAppContext,
    ) {
        use super::abrir_dialog_formulario;
        use crate::test_support::{abrir_contexto_modal, dibujar, pulsar, pulsar_y_cerrar};
        use gpui_kit::{px, rems, size};

        let padre = abrir_ventana_prueba(cx);
        padre.simulate_resize(size(px(1000.), px(800.)));

        let debe_fallar = Rc::new(Cell::new(true));
        let guardados = Rc::new(Cell::new(0u32));

        let f_flag = Rc::clone(&debe_fallar);
        let g_count = Rc::clone(&guardados);
        padre.update(|window, cx| {
            abrir_dialog_formulario(
                "Prueba formulario",
                rems(28.),
                rems(18.),
                "Guardar",
                move |_, cx| {
                    cx.new(|_| FormSimulado {
                        debe_fallar: f_flag,
                        guardados: g_count,
                        error: None,
                    })
                },
                window,
                cx,
            );
        });
        let mut modal = abrir_contexto_modal(padre, size(px(440.), px(300.)));

        // Con error: al pulsar Guardar muestra error-banner y NO cierra el modal.
        pulsar(&mut modal, "dialog-form-guardar");
        assert_eq!(padre.windows().len(), 2);
        assert_eq!(guardados.get(), 1);
        assert!(modal.debug_bounds("error-banner").is_some());

        // Con éxito: Enter confirma y cierra el modal.
        debe_fallar.set(false);
        modal.simulate_keystrokes("enter");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(guardados.get(), 2);

        // Cancelar desde botón cierra sin llamar a guardar.
        let g_cancel = Rc::new(Cell::new(0u32));
        let g_cancel_clon = Rc::clone(&g_cancel);
        padre.update(|window, cx| {
            abrir_dialog_formulario(
                "Prueba cancelar",
                rems(28.),
                rems(18.),
                "Guardar",
                move |_, cx| {
                    cx.new(|_| FormSimulado {
                        debe_fallar: Rc::new(Cell::new(false)),
                        guardados: g_cancel_clon,
                        error: None,
                    })
                },
                window,
                cx,
            );
        });
        let mut modal_cancel = abrir_contexto_modal(padre, size(px(440.), px(300.)));
        dibujar(&mut modal_cancel);
        pulsar_y_cerrar(&mut modal_cancel, "dialog-form-cancelar");
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(g_cancel.get(), 0);
    }
}
