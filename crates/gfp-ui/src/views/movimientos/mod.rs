pub(super) mod formulario;
mod transferencia;

use gfp_dominio::entidades::{CuentaId, Movimiento};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{
    ActiveTheme, Disableable, Sizable, StyledExt, WindowExt, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::components::form::toggle_button;
use crate::components::{EmptyState, PageHeader, RowActions};
use crate::format::{etiqueta_clasificacion, etiqueta_estado, formatear_dinero};
use crate::store::{AppStore, AppStoreEvent};

use self::formulario::{abrir_dialog_eliminar_movimiento, abrir_dialog_movimiento};
use self::transferencia::abrir_dialog_transferencia;

#[derive(Clone)]
struct FilaMovimiento {
    movimiento: Movimiento,
    fecha: String,
    descripcion: String,
    cuenta: String,
    categoria: String,
    monto: String,
}

#[derive(Clone, Copy)]
struct ColumnasVisibles {
    cuenta: bool,
    categoria: bool,
    estado: bool,
}

impl ColumnasVisibles {
    fn desde_ancho(ancho: Pixels) -> Self {
        Self {
            cuenta: ancho >= px(960.),
            categoria: ancho >= px(1100.),
            estado: ancho >= px(1200.),
        }
    }
}

pub struct MovimientosView {
    store: Entity<AppStore>,
    filtro_cuenta: Option<CuentaId>,
    _subscription: Subscription,
}

impl MovimientosView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_this, _store, _event: &AppStoreEvent, cx| {
            cx.notify();
        });
        Self {
            store,
            filtro_cuenta: None,
            _subscription: subscription,
        }
    }

    fn render_filtros(&self, cx: &Context<Self>) -> impl IntoElement {
        let cuentas = self.store.read(cx).cuentas().to_vec();
        let filtro_actual = self.filtro_cuenta;

        h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                toggle_button(
                    "filtro-cta-todas",
                    "Todas las cuentas",
                    None,
                    filtro_actual.is_none(),
                    cx.listener(|this, _, _, cx| {
                        this.filtro_cuenta = None;
                        cx.notify();
                    }),
                )
                .small(),
            )
            .children(cuentas.into_iter().map(|cuenta| {
                let id = cuenta.id;
                toggle_button(
                    ("filtro-cta", id.0 as usize),
                    cuenta.nombre,
                    None,
                    filtro_actual == Some(id),
                    cx.listener(move |this, _, _, cx| {
                        this.filtro_cuenta = Some(id);
                        cx.notify();
                    }),
                )
                .small()
            }))
    }
}

impl Render for MovimientosView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columnas = ColumnasVisibles::desde_ancho(window.viewport_size().width);
        let store = self.store.read(cx);
        let filtro_cuenta = self.filtro_cuenta;

        let filas: Vec<FilaMovimiento> = store
            .movimientos()
            .iter()
            .rev()
            .filter(|m| filtro_cuenta.is_none_or(|id| m.cuenta_id == id))
            .map(|m| FilaMovimiento {
                movimiento: m.clone(),
                fecha: m.fecha.to_string(),
                descripcion: if m.descripcion.is_empty() {
                    "(Sin descripción)".to_string()
                } else {
                    m.descripcion.clone()
                },
                cuenta: store.nombre_cuenta(m.cuenta_id),
                categoria: store.categoria_movimiento(m),
                monto: formatear_dinero(m.monto.monto, &m.monto.moneda, store.formato_numero()),
            })
            .collect();

        let total = filas.len();
        let store_recargar = self.store.clone();
        let store_transferir = self.store.clone();
        let store_nuevo = self.store.clone();

        v_flex()
            .size_full()
            .min_w_0()
            .gap_4()
            .child(
                PageHeader::new("Movimientos")
                    .subtitle(if total == 1 {
                        "1 movimiento".into()
                    } else {
                        format!("{total} movimientos")
                    })
                    .action(
                        Button::new("mov-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_recargar.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("mov-transferir")
                            .outline()
                            .icon(IconName::ArrowLeftRight)
                            .label("Transferir")
                            .when(store.cuentas().len() < 2, |b| {
                                b.disabled(true)
                                    .tooltip("Registra dos cuentas para transferir")
                            })
                            .on_click(move |_, window, cx| {
                                abrir_dialog_transferencia(store_transferir.clone(), window, cx);
                            }),
                    )
                    .action(
                        Button::new("mov-nuevo")
                            .primary()
                            .icon(IconName::Plus)
                            .label("Nuevo movimiento")
                            .when(store.cuentas().is_empty(), |b| {
                                b.disabled(true).tooltip("Crea una cuenta primero")
                            })
                            .on_click(move |_, window, cx| {
                                abrir_dialog_movimiento(store_nuevo.clone(), None, window, cx);
                            }),
                    ),
            )
            .child(self.render_filtros(cx))
            .child(render_tabla_movimientos(
                self.store.clone(),
                filas,
                columnas,
                cx,
            ))
    }
}

fn render_tabla_movimientos(
    store: Entity<AppStore>,
    filas: Vec<FilaMovimiento>,
    cols: ColumnasVisibles,
    cx: &App,
) -> AnyElement {
    if filas.is_empty() {
        let mensaje = if store.read(cx).cuentas().is_empty() {
            "Crea una cuenta en Cuentas para registrar tu primer movimiento."
        } else {
            "No hay movimientos para esta selección. Prueba otra cuenta o usa «Nuevo movimiento»."
        };
        return EmptyState::new(mensaje).into_any_element();
    }

    let theme = cx.theme();

    v_flex()
        .flex_1()
        .min_w_0()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(render_encabezado_tabla(cols, cx))
        .child(
            v_flex().flex_1().min_w_0().overflow_y_scrollbar().children(
                filas
                    .into_iter()
                    .enumerate()
                    .map(|(idx, fila)| render_fila_movimiento(store.clone(), idx, fila, cols, cx)),
            ),
        )
        .into_any_element()
}

fn render_encabezado_tabla(cols: ColumnasVisibles, cx: &App) -> impl IntoElement {
    let theme = cx.theme();

    h_flex()
        .w_full()
        .min_w_0()
        .gap_3()
        .px_4()
        .py_2()
        .bg(theme.secondary)
        .border_b_1()
        .border_color(theme.border)
        .text_xs()
        .font_semibold()
        .text_color(theme.muted_foreground)
        .child(celda_fija(px(90.), "Fecha"))
        .child(celda_flexible("Descripción"))
        .when(cols.cuenta, |el| el.child(celda_fija(px(120.), "Cuenta")))
        .when(cols.categoria, |el| {
            el.child(celda_fija(px(115.), "Categoría"))
        })
        .child(celda_fija(px(105.), "Tipo"))
        .when(cols.estado, |el| el.child(celda_fija(px(100.), "Estado")))
        .child(celda_fija(px(168.), "Monto").text_right())
        .child(celda_fija(px(64.), "").text_right())
}

fn render_fila_movimiento(
    store: Entity<AppStore>,
    idx: usize,
    fila: FilaMovimiento,
    cols: ColumnasVisibles,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let mov_id = fila.movimiento.id;
    let mov_editar = fila.movimiento.clone();
    let mov_eliminar = fila.movimiento.clone();
    let fila_detalle = fila.clone();
    let store_editar = store.clone();
    let store_eliminar = store;

    h_flex()
        .id(("mov-row", mov_id.0 as usize))
        .w_full()
        .min_w_0()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(theme.secondary))
        .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
        .on_click(move |_, window, cx| {
            abrir_dialog_detalle(fila_detalle.clone(), window, cx);
        })
        .child(
            celda_fija(px(90.), fila.fecha)
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.muted_foreground),
        )
        .child(
            celda_flexible(fila.descripcion)
                .font_medium()
                .text_color(theme.foreground),
        )
        .when(cols.cuenta, |el| {
            el.child(celda_fija(px(120.), fila.cuenta).text_color(theme.foreground))
        })
        .when(cols.categoria, |el| {
            el.child(celda_fija(px(115.), fila.categoria).text_color(theme.muted_foreground))
        })
        .child(
            div()
                .w(px(105.))
                .flex_shrink_0()
                .overflow_hidden()
                .child(tag_clasificacion(&fila.movimiento.transaccion)),
        )
        .when(cols.estado, |el| {
            el.child(
                div()
                    .w(px(100.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(tag_estado(&fila.movimiento.estado)),
            )
        })
        .child(
            celda_fija(px(168.), fila.monto)
                .text_right()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground),
        )
        .child(
            h_flex()
                .w(px(64.))
                .flex_shrink_0()
                .justify_end()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    RowActions::new("mov", mov_id.0 as usize)
                        .on_edit(move |window, cx| {
                            abrir_dialog_movimiento(
                                store_editar.clone(),
                                Some(mov_editar.clone()),
                                window,
                                cx,
                            );
                        })
                        .on_delete(move |window, cx| {
                            abrir_dialog_eliminar_movimiento(
                                store_eliminar.clone(),
                                mov_eliminar.clone(),
                                window,
                                cx,
                            );
                        }),
                ),
        )
}

fn celda_fija(ancho: Pixels, texto: impl Into<SharedString>) -> Div {
    div()
        .w(ancho)
        .flex_shrink_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(texto.into())
}

fn celda_flexible(texto: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(texto.into())
}

fn abrir_dialog_detalle(fila: FilaMovimiento, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _window, cx| {
        let theme = cx.theme();
        let linea = |etiqueta: &'static str, valor: String| {
            h_flex()
                .w_full()
                .justify_between()
                .gap_4()
                .py_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(etiqueta),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .child(valor),
                )
        };

        dialog
            .centered()
            .title(format!("Movimiento #{}", fila.movimiento.id))
            .w(px(460.))
            .child(
                v_flex()
                    .gap_2()
                    .py_2()
                    .child(linea("Fecha", fila.fecha.clone()))
                    .child(linea("Cuenta", fila.cuenta.clone()))
                    .child(linea(
                        "Categoría",
                        if matches!(
                            fila.movimiento.transaccion,
                            gfp_dominio::entidades::ClasificacionTransaccion::Transferencia
                        ) {
                            "Movimiento entre cuentas".into()
                        } else {
                            fila.categoria.clone()
                        },
                    ))
                    .child(linea(
                        "Tipo",
                        etiqueta_clasificacion(&fila.movimiento.transaccion).to_string(),
                    ))
                    .child(linea(
                        "Estado",
                        etiqueta_estado(&fila.movimiento.estado).to_string(),
                    ))
                    .child(linea(
                        "Flujo",
                        crate::format::etiqueta_flujo(&fila.movimiento.tipo).into(),
                    ))
                    .child(linea("Monto", fila.monto.clone()))
                    .child(
                        v_flex()
                            .gap_1()
                            .pt_2()
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(theme.muted_foreground)
                                    .child("Descripción"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.foreground)
                                    .child(fila.descripcion.clone()),
                            ),
                    ),
            )
            .footer(
                h_flex().w_full().justify_end().child(
                    Button::new("mov-detalle-cerrar")
                        .primary()
                        .label("Cerrar")
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ),
            )
    });
}
