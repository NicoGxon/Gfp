use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::actions::{Cancel, Confirm};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Icon, StyledExt, TitleBar, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::apariencia::fondo_ventana_actual;
use crate::components::ButtonEtiquetaExt;
use crate::components::escala::{limite_en_viewport, rem_seguro};
use crate::components::title_bar::altura_barra_titulo;

/// Anchos semánticos reutilizables para ventanas modales en unidades `rem`.
pub const ANCHO_COMPACTO: Rems = rems(26.25);
pub const ANCHO_DETALLE: Rems = rems(28.75);
pub const ANCHO_FORMULARIO: Rems = rems(32.5);

/// Altos semánticos reutilizables para ventanas modales en unidades `rem`.
pub const ALTO_CONFIRMACION: Rems = rems(14.5);
pub const ALTO_COMPACTO: Rems = rems(22.);
pub const ALTO_DETALLE: Rems = rems(28.);
pub const ALTO_DETALLE_DEUDA: Rems = rems(35.);
pub const ALTO_FORMULARIO: Rems = rems(32.);

/// Contrato común para cualquier formulario renderizado dentro de una ventana modal.
/// Encapsula la lectura de inputs, validación y persistencia en `AppStore`.
pub trait FormularioDialog: Render + 'static {
    /// Valida y guarda los datos del formulario.
    /// Devuelve `Ok(mensaje_exito)` o `Err(mensaje_error)`.
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String>;

    /// Actualiza el mensaje de error inline del formulario.
    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>);
}

type ConstructorElemento = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type CallbackConfirmar = Rc<dyn Fn(&mut Window, &mut App) -> bool>;
type CallbackCerrar = Rc<dyn Fn(&mut Window, &mut App)>;
pub(crate) type CallbackAlAbrir = Box<dyn FnOnce(AnyWindowHandle, &mut App)>;

/// Configuración externa de geometría y ciclo de vida de una ventana modal nativa.
pub(crate) struct ConfigVentanaModal {
    pub titulo: SharedString,
    pub tamano: Size<Pixels>,
    pub tamano_min: Size<Pixels>,
    pub al_abrir: Option<CallbackAlAbrir>,
}

/// Especificación de contenido e interacción de una ventana modal nativa (`WindowKind::Dialog`).
pub(crate) struct OpcionesVentanaModal {
    pub titulo: SharedString,
    pub cuerpo_sin_relleno: bool,
    pub on_ok: Option<CallbackConfirmar>,
    pub on_close: Option<CallbackCerrar>,
}

/// Envía una notificación a la ventana padre (por ejemplo, tras confirmar y cerrar un modal).
pub(crate) fn notificar_en_ventana(
    destino: AnyWindowHandle,
    notificacion: Notification,
    cx: &mut App,
) {
    let _ = destino.update(cx, |_, window, cx| {
        window.push_notification(notificacion, cx);
    });
}

fn acotar_tamano_en_pantalla(
    ancho: Pixels,
    alto: Pixels,
    pantalla: Option<Size<Pixels>>,
) -> Size<Pixels> {
    let mut w = ancho.max(px(280.));
    let mut h = alto.max(px(180.));
    if let Some(pantalla) = pantalla {
        w = w.min(limite_en_viewport(pantalla.width, 0.92, px(320.)));
        h = h.min(limite_en_viewport(pantalla.height, 0.90, px(200.)));
    }
    size(w, h)
}

fn acotar_tamano_modal(
    ancho: Pixels,
    alto: Pixels,
    ventana_padre: &Window,
    cx: &App,
) -> Size<Pixels> {
    let pantalla = ventana_padre
        .display(cx)
        .or_else(|| cx.primary_display())
        .map(|d| d.visible_bounds().size);
    acotar_tamano_en_pantalla(ancho, alto, pantalla)
}

struct VentanaModal {
    titulo: SharedString,
    focus_handle: FocusHandle,
    cuerpo: ConstructorElemento,
    pie: Option<ConstructorElemento>,
    cuerpo_sin_relleno: bool,
    on_ok: Option<CallbackConfirmar>,
    on_close: Option<CallbackCerrar>,
    cerrado: Rc<Cell<bool>>,
}

impl VentanaModal {
    fn ejecutar_cierre_una_vez(
        cerrado: &Cell<bool>,
        on_close: Option<&CallbackCerrar>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if cerrado.replace(true) {
            return;
        }
        if let Some(cb) = on_close {
            cb(window, cx);
        }
    }

    fn cerrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::ejecutar_cierre_una_vez(&self.cerrado, self.on_close.as_ref(), window, cx);
        window.remove_window();
    }

    fn confirmar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(on_ok) = self.on_ok.clone()
            && on_ok(window, cx)
        {
            self.cerrar(window, cx);
        }
    }
}

impl Render for VentanaModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cuerpo = (self.cuerpo)(window, cx);
        let pie = self.pie.as_ref().map(|construir| construir(window, cx));
        let theme = cx.theme();
        let foreground = theme.foreground;
        let border = theme.border;
        let altura_barra = altura_barra_titulo(window.rem_size());

        let barra_titulo = TitleBar::new()
            .window_controls(false)
            .w_full()
            .h(altura_barra)
            .px_4()
            .child(
                h_flex()
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_semibold()
                            .text_color(foreground)
                            .child(self.titulo.clone()),
                    )
                    .child(
                        Button::new("dialog-cerrar")
                            .debug_selector(|| "dialog-cerrar".into())
                            .size(px(26.))
                            .p_0()
                            .tooltip("Cerrar")
                            .accessibility_label("Cerrar")
                            .custom(
                                ButtonCustomVariant::new(cx)
                                    .color(theme.transparent)
                                    .foreground(theme.secondary_foreground)
                                    .hover(theme.danger)
                                    .hover_foreground(theme.danger_foreground)
                                    .active(theme.danger_active),
                            )
                            .child(Icon::new(IconName::WindowClose).size(px(14.)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.cerrar(window, cx);
                            })),
                    ),
            );

        v_flex()
            .debug_selector(|| "dialog-0".into())
            .size_full()
            .key_context("Dialog")
            .track_focus(&self.focus_handle)
            .text_color(foreground)
            .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                this.cerrar(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                this.confirmar(window, cx);
            }))
            .child(barra_titulo)
            .child(if self.cuerpo_sin_relleno {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(cuerpo)
                    .into_any_element()
            } else {
                div()
                    .id("dialog-body")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px_5()
                    .py_4()
                    .overflow_y_scrollbar()
                    .child(cuerpo)
                    .into_any_element()
            })
            .when_some(pie, |el, footer| {
                el.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .px_5()
                        .py_3()
                        .border_t_1()
                        .border_color(border)
                        .child(footer),
                )
            })
    }
}

/// Abre una ventana modal nativa (`WindowKind::Dialog`) con la opacidad y blur activos.
pub(crate) fn abrir_ventana_modal(
    ventana_padre: &Window,
    config: ConfigVentanaModal,
    construir: impl FnOnce(
        &mut Window,
        &mut App,
    ) -> (OpcionesVentanaModal, ConstructorElemento, Option<ConstructorElemento>)
        + 'static,
    cx: &mut App,
) {
    let display_id = ventana_padre.display(cx).map(|d| d.id());
    let tamano = acotar_tamano_modal(config.tamano.width, config.tamano.height, ventana_padre, cx);
    let min_size = size(
        config.tamano_min.width.min(tamano.width),
        config.tamano_min.height.min(tamano.height),
    );
    let window_background = fondo_ventana_actual(cx);

    let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            display_id,
            tamano,
            cx,
        ))),
        window_min_size: Some(min_size),
        titlebar: Some(TitlebarOptions {
            title: Some(config.titulo),
            ..TitleBar::title_bar_options()
        }),
        kind: WindowKind::Dialog,
        is_minimizable: false,
        is_resizable: true,
        window_background,
        app_id: Some("gfp".into()),
        ..TitleBar::window_options()
    };

    let tarea = gpui_kit::open_window(window_options, cx, move |window, cx| {
        let (opciones, cuerpo, pie) = construir(window, cx);
        let cerrado = Rc::new(Cell::new(false));
        let on_close_hook = opciones.on_close.clone();
        let cerrado_hook = Rc::clone(&cerrado);
        window.on_window_should_close(cx, move |window, cx| {
            VentanaModal::ejecutar_cierre_una_vez(
                &cerrado_hook,
                on_close_hook.as_ref(),
                window,
                cx,
            );
            true
        });

        cx.new(|cx| {
            let focus_handle = cx.focus_handle();
            let focus_inicial = focus_handle.clone();
            window.defer(cx, move |window, cx| {
                if window.focused(cx).is_none() {
                    focus_inicial.focus(window, cx);
                }
            });
            VentanaModal {
                titulo: opciones.titulo,
                focus_handle,
                cuerpo,
                pie,
                cuerpo_sin_relleno: opciones.cuerpo_sin_relleno,
                on_ok: opciones.on_ok,
                on_close: opciones.on_close,
                cerrado,
            }
        })
    });

    if let Some(al_abrir) = config.al_abrir {
        cx.spawn(async move |cx| {
            if let Ok((handle, _)) = tarea.await {
                cx.update(|cx| al_abrir(handle, cx));
            }
        })
        .detach();
    } else {
        tarea.detach_and_log_err(cx);
    }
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
    let titulo = titulo.into();
    let titulo_ventana = titulo.clone();
    let rem = rem_seguro(window.rem_size());
    let ancho_px = ancho.to_pixels(rem);
    let alto_px = alto.to_pixels(rem);
    let ventana_padre = window.window_handle();

    abrir_ventana_modal(
        window,
        ConfigVentanaModal {
            titulo: titulo_ventana,
            tamano: size(ancho_px, alto_px),
            tamano_min: size(px(320.), px(220.)),
            al_abrir: None,
        },
        move |modal_window, cx| {
            let form = construir_form(modal_window, cx);
            let form_cuerpo = form.clone();
            let form_click = form.clone();
            let form_ok = form;
            let titulo_modal = titulo.clone();

            let opciones = OpcionesVentanaModal {
                titulo: titulo_modal,
                cuerpo_sin_relleno: false,
                on_ok: Some(Rc::new(move |_, cx| {
                    confirmar_formulario(&form_ok, ventana_padre, cx)
                })),
                on_close: None,
            };

            let cuerpo: ConstructorElemento =
                Box::new(move |_, _| form_cuerpo.clone().into_any_element());
            let pie: ConstructorElemento = Box::new(move |_, _| {
                let form_click = form_click.clone();
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dialog-form-cancelar")
                            .outline()
                            .etiqueta("Cancelar")
                            .on_click(|_, window, _| {
                                window.remove_window();
                            }),
                    )
                    .child(
                        Button::new("dialog-form-guardar")
                            .debug_selector(|| "dialog-form-guardar".into())
                            .primary()
                            .etiqueta(accion)
                            .on_click(move |_, window, cx| {
                                if confirmar_formulario(&form_click, ventana_padre, cx) {
                                    window.remove_window();
                                }
                            }),
                    )
                    .into_any_element()
            });

            (opciones, cuerpo, Some(pie))
        },
        cx,
    );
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

/// Abre una ventana modal nativa de confirmación reutilizable (primaria o destructiva).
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
    let titulo_ventana = titulo.clone();
    let mensaje = mensaje.into();
    let texto_confirmar = texto_confirmar.into();
    let on_confirm = Rc::new(on_confirm);
    let rem = rem_seguro(window.rem_size());
    let ancho_px = ANCHO_COMPACTO.to_pixels(rem);
    let alto_px = ALTO_CONFIRMACION.to_pixels(rem);
    let ventana_padre = window.window_handle();

    abrir_ventana_modal(
        window,
        ConfigVentanaModal {
            titulo: titulo_ventana,
            tamano: size(ancho_px, alto_px),
            tamano_min: size(px(320.), px(180.)),
            al_abrir: None,
        },
        move |_, _| {
            let titulo_modal = titulo.clone();
            let opciones = OpcionesVentanaModal {
                titulo: titulo_modal,
                cuerpo_sin_relleno: false,
                on_ok: None,
                on_close: None,
            };

            let mensaje_cuerpo = mensaje.clone();
            let cuerpo: ConstructorElemento = Box::new(move |_, _| {
                div()
                    .py_1()
                    .text_sm()
                    .child(mensaje_cuerpo.clone())
                    .into_any_element()
            });

            let pie: ConstructorElemento = Box::new(move |_, _| {
                let on_confirm = Rc::clone(&on_confirm);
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
                            .on_click(|_, window, _| {
                                window.remove_window();
                            }),
                    )
                    .child(boton_confirmar.on_click(move |_, window, cx| {
                        let res = on_confirm(window, cx);
                        window.remove_window();
                        let notificacion = match res {
                            Ok(AvisoConfirmacion::Exito(msg)) => Notification::success(msg),
                            Ok(AvisoConfirmacion::Info(msg)) => Notification::info(msg),
                            Err(err) => Notification::error(err),
                        };
                        notificar_en_ventana(ventana_padre, notificacion, cx);
                    }))
                    .into_any_element()
            });

            (opciones, cuerpo, Some(pie))
        },
        cx,
    );
}

/// Abre una ventana modal nativa de confirmación destructiva (ej. eliminar un registro).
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

#[cfg(test)]
mod tests {
    use super::acotar_tamano_en_pantalla;
    use gpui_kit::{px, size};

    #[test]
    fn acotar_tamano_modal_respeta_minimos_y_limites_de_pantalla() {
        assert_eq!(
            acotar_tamano_en_pantalla(px(100.), px(80.), None),
            size(px(280.), px(180.))
        );
        assert_eq!(
            acotar_tamano_en_pantalla(px(520.), px(480.), Some(size(px(1920.), px(1080.)))),
            size(px(520.), px(480.))
        );
        let grande =
            acotar_tamano_en_pantalla(px(1800.), px(1200.), Some(size(px(1366.), px(768.))));
        assert!(grande.width <= px(1366. * 0.92 + 0.01));
        assert!(grande.height <= px(768. * 0.90 + 0.01));

        let diminuta =
            acotar_tamano_en_pantalla(px(520.), px(480.), Some(size(px(300.), px(190.))));
        assert!(diminuta.width <= px(300.));
        assert!(diminuta.height <= px(190.));
    }
}
