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
                    let boton_confirmar =
                        Button::new("dialog-confirm-ok").etiqueta(texto_confirmar.clone());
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
