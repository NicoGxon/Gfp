use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::base::actions::{Cancel, Confirm};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, WindowExt, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::apariencia::fondo_ventana_actual;
use crate::components::escala::{acotar_tamano_a_pantalla, rem_seguro};
use crate::components::title_bar::{barra_titulo_modal, opciones_ventana_base};

type ConstructorElemento = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ConstructorPie = Box<dyn Fn(&CierreModal, &mut Window, &mut App) -> AnyElement>;
type CallbackConfirmar = Rc<dyn Fn(&mut Window, &mut App) -> bool>;
type CallbackCerrar = Rc<dyn Fn(&mut Window, &mut App)>;

/// Grupo de exclusividad de una ventana modal nativa.
/// Permite mantener abierta `Configuración` mientras se ejecuta una operación puntual
/// (p. ej. renombrar/respaldar una base de datos), evitando duplicar ventanas del mismo grupo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum GrupoModal {
    Configuracion,
    Operacion,
}

#[derive(Clone)]
struct ModalActivo {
    handle: AnyWindowHandle,
    cierre: CierreModal,
}

enum EstadoModal {
    Abriendo,
    Abierta(ModalActivo),
}

#[derive(Default)]
struct RegistroModales {
    por_grupo: HashMap<GrupoModal, EstadoModal>,
}

impl Global for RegistroModales {}

/// Si el grupo ya está abriéndose o tiene una ventana viva, la activa y devuelve `true`.
pub(crate) fn enfocar_si_activo(grupo: GrupoModal, cx: &mut App) -> bool {
    let estado = cx
        .try_global::<RegistroModales>()
        .and_then(|reg| reg.por_grupo.get(&grupo))
        .map(|estado| match estado {
            EstadoModal::Abriendo => None,
            EstadoModal::Abierta(activo) => Some(activo.handle),
        });

    match estado {
        Some(None) => true,
        Some(Some(handle)) => {
            if handle
                .update(cx, |_, ventana, _| ventana.activate_window())
                .is_ok()
            {
                true
            } else {
                liberar_grupo_si_coincide(grupo, Some(handle.window_id()), cx);
                false
            }
        }
        None => false,
    }
}

/// Cierra ordenadamente todos los modales activos ejecutando sus hooks `on_close`
/// (por ejemplo, antes de cerrar la aplicación al cerrarse la ventana principal).
pub(crate) fn cerrar_modales_activos(cx: &mut App) {
    if !cx.has_global::<RegistroModales>() {
        return;
    }
    let mut activos = Vec::new();
    cx.update_global::<RegistroModales, _>(|reg, _| {
        for (_, estado) in reg.por_grupo.drain() {
            if let EstadoModal::Abierta(activo) = estado {
                activos.push(activo);
            }
        }
    });

    for activo in activos {
        let _ = activo.handle.update(cx, |_, window, cx| {
            activo.cierre.cerrar(window, cx);
        });
    }
}

fn marcar_abriendo(grupo: GrupoModal, cx: &mut App) {
    if !cx.has_global::<RegistroModales>() {
        cx.set_global(RegistroModales::default());
    }
    cx.update_global::<RegistroModales, _>(|reg, _| {
        reg.por_grupo.insert(grupo, EstadoModal::Abriendo);
    });
}

fn registrar_abierto(grupo: GrupoModal, activo: ModalActivo, cx: &mut App) {
    if !cx.has_global::<RegistroModales>() {
        cx.set_global(RegistroModales::default());
    }
    cx.update_global::<RegistroModales, _>(|reg, _| {
        reg.por_grupo.insert(grupo, EstadoModal::Abierta(activo));
    });
}

fn liberar_si_abriendo(grupo: GrupoModal, cx: &mut App) {
    if !cx.has_global::<RegistroModales>() {
        return;
    }
    cx.update_global::<RegistroModales, _>(|reg, _| {
        if matches!(reg.por_grupo.get(&grupo), Some(EstadoModal::Abriendo)) {
            reg.por_grupo.remove(&grupo);
        }
    });
}

fn liberar_grupo_si_coincide(grupo: GrupoModal, window_id: Option<WindowId>, cx: &mut App) {
    if !cx.has_global::<RegistroModales>() {
        return;
    }
    cx.update_global::<RegistroModales, _>(|reg, _| {
        let coincide = match (reg.por_grupo.get(&grupo), window_id) {
            (Some(EstadoModal::Abierta(activo)), Some(id)) => activo.handle.window_id() == id,
            (Some(_), None) => true,
            _ => false,
        };
        if coincide {
            reg.por_grupo.remove(&grupo);
        }
    });
}

/// Manejador de cierre que garantiza ejecutar `on_close` una sola vez por cualquier vía
/// (botón de barra, `Esc`, botones del pie o cierre nativo del gestor de ventanas).
#[derive(Clone)]
pub(crate) struct CierreModal {
    grupo: GrupoModal,
    cerrado: Rc<Cell<bool>>,
    on_close: Option<CallbackCerrar>,
}

impl CierreModal {
    fn nuevo(grupo: GrupoModal, on_close: Option<CallbackCerrar>) -> Self {
        Self {
            grupo,
            cerrado: Rc::new(Cell::new(false)),
            on_close,
        }
    }

    fn ejecutar_hook(&self, window: &mut Window, cx: &mut App) {
        if self.cerrado.replace(true) {
            return;
        }
        liberar_grupo_si_coincide(self.grupo, Some(window.window_handle().window_id()), cx);
        if let Some(cb) = &self.on_close {
            cb(window, cx);
        }
    }

    pub(crate) fn cerrar(&self, window: &mut Window, cx: &mut App) {
        self.ejecutar_hook(window, cx);
        window.remove_window();
    }
}

/// Especificación fluida del contenido e interacción de una ventana modal nativa.
pub(crate) struct ContenidoModal {
    cuerpo: ConstructorElemento,
    pie: Option<ConstructorPie>,
    cuerpo_sin_relleno: bool,
    on_ok: Option<CallbackConfirmar>,
    on_close: Option<CallbackCerrar>,
}

impl ContenidoModal {
    pub(crate) fn new(cuerpo: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        Self {
            cuerpo: Box::new(cuerpo),
            pie: None,
            cuerpo_sin_relleno: false,
            on_ok: None,
            on_close: None,
        }
    }

    pub(crate) fn sin_relleno(mut self) -> Self {
        self.cuerpo_sin_relleno = true;
        self
    }

    pub(crate) fn pie(
        mut self,
        pie: impl Fn(&CierreModal, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.pie = Some(Box::new(pie));
        self
    }

    pub(crate) fn on_ok(
        mut self,
        on_ok: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_ok = Some(Rc::new(on_ok));
        self
    }

    pub(crate) fn on_close(
        mut self,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(on_close));
        self
    }
}

/// Builder ergonómico para abrir ventanas modales nativas (`WindowKind::Dialog`)
/// heredando la opacidad y el efecto de fondo activos.
pub(crate) struct Modal {
    titulo: SharedString,
    tamano: Size<Pixels>,
    tamano_min: Size<Pixels>,
    grupo: GrupoModal,
}

impl Modal {
    pub(crate) fn new(titulo: impl Into<SharedString>, tamano: Size<Pixels>) -> Self {
        Self {
            titulo: titulo.into(),
            tamano,
            tamano_min: size(px(320.), px(200.)),
            grupo: GrupoModal::Operacion,
        }
    }

    pub(crate) fn en_rems(
        titulo: impl Into<SharedString>,
        ancho: Rems,
        alto: Rems,
        window: &Window,
    ) -> Self {
        let rem = rem_seguro(window.rem_size());
        Self::new(titulo, size(ancho.to_pixels(rem), alto.to_pixels(rem)))
    }

    pub(crate) fn tamano_min(mut self, tamano_min: Size<Pixels>) -> Self {
        self.tamano_min = tamano_min;
        self
    }

    pub(crate) fn grupo(mut self, grupo: GrupoModal) -> Self {
        self.grupo = grupo;
        self
    }

    pub(crate) fn abrir(
        self,
        ventana_padre: &Window,
        construir: impl FnOnce(&mut Window, &mut App) -> ContenidoModal + 'static,
        cx: &mut App,
    ) {
        let grupo = self.grupo;
        if enfocar_si_activo(grupo, cx) {
            return;
        }
        marcar_abriendo(grupo, cx);

        let display_id = ventana_padre.display(cx).map(|d| d.id());
        let pantalla = ventana_padre
            .display(cx)
            .or_else(|| cx.primary_display())
            .map(|d| d.visible_bounds().size);
        let tamano = acotar_tamano_a_pantalla(
            self.tamano,
            size(px(280.), px(180.)),
            pantalla,
            size(px(320.), px(200.)),
        );
        let min_size = size(
            self.tamano_min.width.min(tamano.width),
            self.tamano_min.height.min(tamano.height),
        );
        let titulo_barra = self.titulo.clone();

        let window_options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                display_id, tamano, cx,
            ))),
            window_min_size: Some(min_size),
            kind: WindowKind::Dialog,
            is_minimizable: false,
            is_resizable: true,
            ..opciones_ventana_base(self.titulo, fondo_ventana_actual(cx))
        };

        let tarea = gpui_kit::open_window(window_options, cx, move |window, cx| {
            let contenido = construir(window, cx);
            let cierre = CierreModal::nuevo(grupo, contenido.on_close);
            let handle = window.window_handle();
            registrar_abierto(
                grupo,
                ModalActivo {
                    handle,
                    cierre: cierre.clone(),
                },
                cx,
            );

            let cierre_hook = cierre.clone();
            window.on_window_should_close(cx, move |window, cx| {
                cierre_hook.ejecutar_hook(window, cx);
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
                    titulo: titulo_barra,
                    focus_handle,
                    cuerpo: contenido.cuerpo,
                    pie: contenido.pie,
                    cuerpo_sin_relleno: contenido.cuerpo_sin_relleno,
                    on_ok: contenido.on_ok,
                    cierre,
                }
            })
        });

        cx.spawn(async move |cx| {
            if let Err(err) = tarea.await {
                tracing::error!(error = %err, "No se pudo abrir la ventana modal");
                cx.update(|cx| liberar_si_abriendo(grupo, cx));
            }
        })
        .detach();
    }
}

/// Envía una notificación a la ventana padre (por ejemplo, tras confirmar y cerrar un modal).
pub(super) fn notificar_en_ventana(
    destino: AnyWindowHandle,
    notificacion: Notification,
    cx: &mut App,
) {
    let _ = destino.update(cx, |_, window, cx| {
        window.push_notification(notificacion, cx);
    });
}

struct VentanaModal {
    titulo: SharedString,
    focus_handle: FocusHandle,
    cuerpo: ConstructorElemento,
    pie: Option<ConstructorPie>,
    cuerpo_sin_relleno: bool,
    on_ok: Option<CallbackConfirmar>,
    cierre: CierreModal,
}

impl VentanaModal {
    fn cerrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cierre.cerrar(window, cx);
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
        let cierre = self.cierre.clone();
        let pie = self
            .pie
            .as_ref()
            .map(|construir| construir(&cierre, window, cx));
        let theme = cx.theme();
        let foreground = theme.foreground;
        let border = theme.border;
        let barra_titulo = barra_titulo_modal(
            self.titulo.clone(),
            move |window, cx| cierre.cerrar(window, cx),
            window,
            cx,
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

#[cfg(all(test, debug_assertions))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::component::Root;
    use gpui_kit::component::button::Button;
    use gpui_kit::{
        AppContext, InteractiveElement, IntoElement, ParentElement, TestAppContext, div, px, size,
    };

    use super::{ContenidoModal, GrupoModal, Modal, cerrar_modales_activos};
    use crate::components::ButtonEtiquetaExt;
    use crate::test_support::{abrir_contexto_modal, pulsar_y_cerrar};

    #[gpui_kit::test]
    fn on_close_se_ejecuta_una_sola_vez_al_cerrar_desde_pie_o_escape(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1000.), px(800.)));

        let abrir_y_contar = |padre: &mut gpui_kit::VisualTestContext| -> Rc<Cell<u32>> {
            let cierres = Rc::new(Cell::new(0u32));
            let cierres_hook = Rc::clone(&cierres);
            padre.update(|window, cx| {
                Modal::new("Prueba cierre", size(px(400.), px(240.))).abrir(
                    window,
                    move |_, _| {
                        ContenidoModal::new(|_, _| div().child("contenido").into_any_element())
                            .pie(|cierre, _, _| {
                                let cierre = cierre.clone();
                                Button::new("test-pie-cerrar")
                                    .debug_selector(|| "test-pie-cerrar".into())
                                    .outline()
                                    .etiqueta("Cerrar")
                                    .on_click(move |_, window, cx| cierre.cerrar(window, cx))
                                    .into_any_element()
                            })
                            .on_close(move |_, _| {
                                cierres_hook.set(cierres_hook.get() + 1);
                            })
                    },
                    cx,
                );
            });
            cierres
        };

        // 1. Cierre desde botón en el pie.
        let cierres_pie = abrir_y_contar(padre);
        let mut modal = abrir_contexto_modal(padre, size(px(400.), px(240.)));
        pulsar_y_cerrar(&mut modal, "test-pie-cerrar");
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(cierres_pie.get(), 1);

        // 2. Cierre con Escape.
        let cierres_esc = abrir_y_contar(padre);
        let mut modal = abrir_contexto_modal(padre, size(px(400.), px(240.)));
        modal.simulate_keystrokes("escape");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(cierres_esc.get(), 1);

        // 3. Cierre con el botón de la barra de título (si hay controles de cliente).
        let cierres_barra = abrir_y_contar(padre);
        let mut modal = abrir_contexto_modal(padre, size(px(400.), px(240.)));
        if modal.debug_bounds("dialog-cerrar").is_some() {
            pulsar_y_cerrar(&mut modal, "dialog-cerrar");
        } else {
            modal.simulate_keystrokes("escape");
            padre.run_until_parked();
        }
        assert_eq!(padre.windows().len(), 1);
        assert_eq!(cierres_barra.get(), 1);
    }

    #[gpui_kit::test]
    fn grupos_evitan_duplicados_permiten_coexistir_y_cerrar_activos_ejecuta_hooks(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1000.), px(800.)));

        let cierres_op = Rc::new(Cell::new(0u32));
        let cierres_cfg = Rc::new(Cell::new(0u32));

        // Dos aperturas seguidas en GrupoModal::Operacion solo abren una ventana.
        let op_hook = Rc::clone(&cierres_op);
        padre.update(|window, cx| {
            Modal::new("Operación 1", size(px(400.), px(240.))).abrir(
                window,
                move |_, _| {
                    ContenidoModal::new(|_, _| div().child("op1").into_any_element())
                        .on_close(move |_, _| op_hook.set(op_hook.get() + 1))
                },
                cx,
            );
            Modal::new("Operación 2", size(px(400.), px(240.))).abrir(
                window,
                |_, _| ContenidoModal::new(|_, _| div().child("op2").into_any_element()),
                cx,
            );
        });
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 2);

        // GrupoModal::Configuracion puede coexistir con GrupoModal::Operacion.
        let cfg_hook = Rc::clone(&cierres_cfg);
        padre.update(|window, cx| {
            Modal::new("Configuración", size(px(600.), px(400.)))
                .grupo(GrupoModal::Configuracion)
                .abrir(
                    window,
                    move |_, _| {
                        ContenidoModal::new(|_, _| div().child("cfg").into_any_element())
                            .on_close(move |_, _| cfg_hook.set(cfg_hook.get() + 1))
                    },
                    cx,
                );
        });
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 3);

        // Otro intento de abrir en Operacion mientras sigue abierta no añade una cuarta ventana.
        padre.update(|window, cx| {
            Modal::new("Operación 3", size(px(400.), px(240.))).abrir(
                window,
                |_, _| ContenidoModal::new(|_, _| div().child("op3").into_any_element()),
                cx,
            );
        });
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 3);

        // Cierre limpio al cerrar la ventana principal: dispara ambos on_close y cierra ambos modales.
        cx.update(cerrar_modales_activos);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
        assert_eq!(cierres_op.get(), 1);
        assert_eq!(cierres_cfg.get(), 1);
    }
}
