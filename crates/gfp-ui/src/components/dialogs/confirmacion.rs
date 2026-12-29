use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::h_flex;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;

use super::ventana::{ContenidoModal, Modal, notificar_en_ventana};
use super::{ALTO_CONFIRMACION, ANCHO_COMPACTO};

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

/// Abre una ventana modal nativa de confirmación reutilizable (primaria o destructiva).
pub fn abrir_dialog_confirmar_accion(
    titulo: impl Into<SharedString>,
    mensaje: impl Into<SharedString>,
    texto_confirmar: impl Into<SharedString>,
    estilo: EstiloConfirmacion,
    on_confirm: impl Fn(&mut App) -> Result<AvisoConfirmacion, String> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let mensaje = mensaje.into();
    let texto_confirmar = texto_confirmar.into();
    let on_confirm = Rc::new(on_confirm);
    let ventana_padre = window.window_handle();

    Modal::en_rems(titulo, ANCHO_COMPACTO, ALTO_CONFIRMACION, window)
        .tamano_min(size(px(320.), px(180.)))
        .abrir(
            window,
            move |_, _| {
                let mensaje_cuerpo = mensaje.clone();
                ContenidoModal::new(move |_, _| {
                    div()
                        .py_1()
                        .text_sm()
                        .child(mensaje_cuerpo.clone())
                        .into_any_element()
                })
                .pie(move |cierre, _, _| {
                    let on_confirm = Rc::clone(&on_confirm);
                    let cierre_cancelar = cierre.clone();
                    let cierre_confirmar = cierre.clone();
                    let boton_confirmar = Button::new("dialog-confirm-ok")
                        .debug_selector(|| "dialog-confirm-ok".into())
                        .etiqueta(texto_confirmar.clone());
                    let boton_confirmar = match estilo {
                        EstiloConfirmacion::Primario => boton_confirmar.primary(),
                        EstiloConfirmacion::Peligro => boton_confirmar.danger(),
                    };

                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("dialog-confirm-cancelar")
                                .debug_selector(|| "dialog-confirm-cancelar".into())
                                .outline()
                                .etiqueta("Cancelar")
                                .on_click(move |_, window, cx| {
                                    cierre_cancelar.cerrar(window, cx);
                                }),
                        )
                        .child(boton_confirmar.on_click(move |_, window, cx| {
                            let res = on_confirm(cx);
                            cierre_confirmar.cerrar(window, cx);
                            let notificacion = match res {
                                Ok(AvisoConfirmacion::Exito(msg)) => Notification::success(msg),
                                Ok(AvisoConfirmacion::Info(msg)) => Notification::info(msg),
                                Err(err) => Notification::error(err),
                            };
                            notificar_en_ventana(ventana_padre, notificacion, cx);
                        }))
                        .into_any_element()
                })
            },
            cx,
        );
}

/// Abre una ventana modal nativa de confirmación destructiva (ej. eliminar un registro).
pub fn abrir_dialog_confirmar(
    titulo: impl Into<SharedString>,
    mensaje: impl Into<SharedString>,
    texto_confirmar: impl Into<SharedString>,
    on_confirm: impl Fn(&mut App) -> Result<String, String> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    abrir_dialog_confirmar_accion(
        titulo,
        mensaje,
        texto_confirmar,
        EstiloConfirmacion::Peligro,
        move |cx| on_confirm(cx).map(AvisoConfirmacion::Exito),
        window,
        cx,
    );
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{TestAppContext, px, size};

    use super::{AvisoConfirmacion, EstiloConfirmacion, abrir_dialog_confirmar, abrir_dialog_confirmar_accion};
    use crate::test_support::{abrir_contexto_modal, abrir_ventana_prueba, pulsar_y_cerrar};

    #[gpui_kit::test]
    fn confirmacion_cancela_sin_ejecutar_y_confirma_cerrando_en_exito_o_error(
        cx: &mut TestAppContext,
    ) {
        let padre = abrir_ventana_prueba(cx);
        padre.simulate_resize(size(px(1000.), px(800.)));

        // 1. Cancelar cierra sin invocar `on_confirm`.
        let ejecutado = Rc::new(Cell::new(0u32));
        let ej_cancel = Rc::clone(&ejecutado);
        padre.update(|window, cx| {
            abrir_dialog_confirmar(
                "Eliminar elemento",
                "¿Seguro?",
                "Eliminar",
                move |_| {
                    ej_cancel.set(ej_cancel.get() + 1);
                    Ok("Eliminado".into())
                },
                window,
                cx,
            );
        });
        let mut modal = abrir_contexto_modal(padre, size(px(400.), px(220.)));
        pulsar_y_cerrar(&mut modal, "dialog-confirm-cancelar");
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(ejecutado.get(), 0);

        // 2. Confirmar con éxito ejecuta callback y cierra la ventana.
        let ej_ok = Rc::clone(&ejecutado);
        padre.update(|window, cx| {
            abrir_dialog_confirmar(
                "Eliminar elemento",
                "¿Seguro?",
                "Eliminar",
                move |_| {
                    ej_ok.set(ej_ok.get() + 1);
                    Ok("Eliminado".into())
                },
                window,
                cx,
            );
        });
        let mut modal_ok = abrir_contexto_modal(padre, size(px(400.), px(220.)));
        pulsar_y_cerrar(&mut modal_ok, "dialog-confirm-ok");
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(ejecutado.get(), 1);

        // 3. Confirmar con acción primaria y resultado Err / Info también cierra y notifica sin pánico.
        let ej_err = Rc::clone(&ejecutado);
        padre.update(|window, cx| {
            abrir_dialog_confirmar_accion(
                "Confirmar acción",
                "¿Continuar?",
                "Aceptar",
                EstiloConfirmacion::Primario,
                move |_| {
                    let veces = ej_err.get() + 1;
                    ej_err.set(veces);
                    if veces == 2 {
                        Err("No se puede eliminar porque está en uso".into())
                    } else {
                        Ok(AvisoConfirmacion::Info("Sin cambios".into()))
                    }
                },
                window,
                cx,
            );
        });
        let mut modal_err = abrir_contexto_modal(padre, size(px(400.), px(220.)));
        pulsar_y_cerrar(&mut modal_err, "dialog-confirm-ok");
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(ejecutado.get(), 2);
    }
}
