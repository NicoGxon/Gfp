mod campos;
pub(super) mod formulario;
mod transferencia;

use gfp_dominio::entidades::{CuentaId, Movimiento};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable, StyledExt, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::components::dialogs::ANCHO_DETALLE;
use crate::components::escala::{ancho_en_rems, rem_seguro};
use crate::components::form::desplegable;
use crate::components::list::radio_interior_tabla;
use crate::components::{EmptyState, PageHeader, RowActions};
use crate::format::{etiqueta_clasificacion, etiqueta_estado, formatear_dinero};
use crate::store::{AppStore, AppStoreEvent};

use self::formulario::{abrir_dialog_eliminar_movimiento, abrir_dialog_movimiento};
use self::transferencia::abrir_dialog_transferencia;
use super::FiltroMovimientos;

#[derive(Clone)]
struct FilaMovimiento {
    movimiento: Movimiento,
    fecha: String,
    descripcion: String,
    cuenta: String,
    categoria: String,
    monto: String,
}

const ANCHO_FECHA: Rems = rems(6.25);
const ANCHO_CUENTA: Rems = rems(7.5);
const ANCHO_CATEGORIA: Rems = rems(7.25);
const ANCHO_TIPO: Rems = rems(6.75);
const ANCHO_ESTADO: Rems = rems(6.5);
const ANCHO_MONTO: Rems = rems(10.5);
const ANCHO_ACCIONES: Rems = rems(4.25);

#[derive(Clone, Copy)]
struct ColumnasVisibles {
    cuenta: bool,
    categoria: bool,
    estado: bool,
}

impl ColumnasVisibles {
    fn desde_ancho(ancho: Pixels, rem: Pixels) -> Self {
        let rems_disponibles = ancho_en_rems(ancho, rem);
        Self {
            cuenta: rems_disponibles >= 60.0,
            categoria: rems_disponibles >= 68.75,
            estado: rems_disponibles >= 75.0,
        }
    }
}

pub struct MovimientosView {
    store: Entity<AppStore>,
    filtro_cuenta: Option<CuentaId>,
    filtro_mes: Option<FiltroMovimientos>,
    _subscription: Subscription,
}

impl MovimientosView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
            if *event == AppStoreEvent::BaseDatosCambiada {
                this.filtro_mes = None;
                this.filtro_cuenta = None;
            } else {
                let store = store.read(cx);
                if this
                    .filtro_mes
                    .as_ref()
                    .is_some_and(|f| !store.existe_moneda(&f.mes.codigo_moneda))
                {
                    this.filtro_mes = None;
                }
                if this
                    .filtro_cuenta
                    .is_some_and(|id| !store.existe_cuenta(id))
                {
                    this.filtro_cuenta = None;
                }
            }
            cx.notify();
        });
        Self {
            store,
            filtro_cuenta: None,
            filtro_mes: None,
            _subscription: subscription,
        }
    }

    pub fn abrir_filtrados(&mut self, filtro: &FiltroMovimientos, cx: &mut Context<Self>) {
        self.filtro_cuenta = None;
        self.filtro_mes = Some(filtro.clone());
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn establecer_filtro_cuenta_prueba(
        &mut self,
        cuenta_id: Option<CuentaId>,
        cx: &mut Context<Self>,
    ) {
        self.filtro_cuenta = cuenta_id;
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn filtro_cuenta_prueba(&self) -> Option<CuentaId> {
        self.filtro_cuenta
    }

    #[cfg(test)]
    pub(crate) fn filtro_mes_prueba(&self) -> Option<&FiltroMovimientos> {
        self.filtro_mes.as_ref()
    }

    fn coincide(&self, m: &Movimiento) -> bool {
        self.filtro_cuenta.is_none_or(|id| m.cuenta_id == id)
            && self
                .filtro_mes
                .as_ref()
                .is_none_or(|filtro| filtro.contiene(m))
    }

    fn render_filtros(&self, cx: &Context<Self>) -> impl IntoElement {
        let opciones = std::iter::once((None, "Todas las cuentas".into()))
            .chain(
                self.store
                    .read(cx)
                    .cuentas()
                    .iter()
                    .filter(|c| {
                        self.filtro_mes
                            .as_ref()
                            .is_none_or(|f| c.moneda.codigo == f.mes.codigo_moneda)
                    })
                    .map(|c| (Some(c.id), format!("{} ({})", c.nombre, c.moneda.codigo))),
            )
            .collect();
        let cuentas = div().w(rems(16.25)).max_w_full().child(desplegable(
            "filtro-cuenta",
            opciones,
            self.filtro_cuenta,
            |this, id| this.filtro_cuenta = id,
            cx,
        ));
        h_flex().flex_wrap().gap_3().child(cuentas).when_some(
            self.filtro_mes.as_ref(),
            |el, filtro| {
                let etiqueta = if filtro.solo_pendientes {
                    format!("Pendientes · {}", filtro.mes.etiqueta())
                } else {
                    filtro.mes.etiqueta()
                };
                el.child(div().text_sm().child(etiqueta)).child(
                    Button::new("mov-quitar-filtro-mes")
                        .debug_selector(|| "mov-quitar-filtro-mes".into())
                        .outline()
                        .label("Quitar filtro")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.filtro_mes = None;
                            cx.notify();
                        })),
                )
            },
        )
    }
}

impl Render for MovimientosView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columnas =
            ColumnasVisibles::desde_ancho(window.viewport_size().width, window.rem_size());
        let store = self.store.read(cx);

        let origen = self
            .filtro_mes
            .as_ref()
            .map(|f| store.movimientos_del_periodo(f.mes.periodo))
            .unwrap_or_else(|| store.movimientos());

        let filas: Vec<FilaMovimiento> = origen
            .iter()
            .rev()
            .filter(|m| self.coincide(m))
            .map(|m| FilaMovimiento {
                movimiento: m.clone(),
                fecha: m.fecha.format(store.formato_fecha().patron()).to_string(),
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
            .child(
                if let Some(filtro) = &self.filtro_mes
                    && filas.is_empty()
                {
                    EmptyState::new(if filtro.solo_pendientes {
                        "No hay movimientos pendientes para esta selección."
                    } else {
                        "No hay movimientos para esta selección."
                    })
                    .into_any_element()
                } else {
                    render_tabla_movimientos(self.store.clone(), filas, columnas, cx)
                },
            )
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
        .rounded_t(radio_interior_tabla(cx))
        .bg(theme.secondary)
        .border_b_1()
        .border_color(theme.border)
        .text_xs()
        .font_semibold()
        .text_color(theme.muted_foreground)
        .child(celda_fija(ANCHO_FECHA, "Fecha"))
        .child(celda_flexible("Descripción"))
        .when(cols.cuenta, |el| {
            el.child(celda_fija(ANCHO_CUENTA, "Cuenta"))
        })
        .when(cols.categoria, |el| {
            el.child(celda_fija(ANCHO_CATEGORIA, "Categoría"))
        })
        .child(celda_fija(ANCHO_TIPO, "Tipo"))
        .when(cols.estado, |el| {
            el.child(celda_fija(ANCHO_ESTADO, "Estado"))
        })
        .child(celda_fija(ANCHO_MONTO, "Monto").text_right())
        .child(celda_fija(ANCHO_ACCIONES, "").text_right())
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
        .debug_selector(move || format!("mov-row-{mov_id}"))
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
            celda_fija(ANCHO_FECHA, fila.fecha)
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.muted_foreground),
        )
        .child(
            celda_flexible(fila.descripcion)
                .font_medium()
                .text_color(theme.foreground),
        )
        .when(cols.cuenta, |el| {
            el.child(celda_fija(ANCHO_CUENTA, fila.cuenta).text_color(theme.foreground))
        })
        .when(cols.categoria, |el| {
            el.child(celda_fija(ANCHO_CATEGORIA, fila.categoria).text_color(theme.muted_foreground))
        })
        .child(
            div()
                .w(ANCHO_TIPO)
                .flex_shrink_0()
                .overflow_hidden()
                .child(tag_clasificacion(&fila.movimiento.transaccion)),
        )
        .when(cols.estado, |el| {
            el.child(
                div()
                    .w(ANCHO_ESTADO)
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(tag_estado(&fila.movimiento.estado)),
            )
        })
        .child(
            celda_fija(ANCHO_MONTO, fila.monto)
                .text_right()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground),
        )
        .child(
            h_flex()
                .w(ANCHO_ACCIONES)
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

fn celda_fija(ancho: Rems, texto: impl Into<SharedString>) -> Div {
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
    window.open_dialog(cx, move |dialog, window, cx| {
        let theme = cx.theme();
        let linea = |etiqueta: &'static str, valor: String| {
            h_flex()
                .w_full()
                .justify_between()
                .gap_4()
                .py_1()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(etiqueta),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_right()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .child(valor),
                )
        };

        dialog
            .centered()
            .title(format!("Movimiento #{}", fila.movimiento.id))
            .w(ANCHO_DETALLE.to_pixels(rem_seguro(window.rem_size())))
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

#[cfg(test)]
mod tests {
    use super::ColumnasVisibles;
    use gpui_kit::px;

    #[test]
    fn columnas_visibles_se_adaptan_al_tamano_de_fuente() {
        let normal = ColumnasVisibles::desde_ancho(px(1120.), px(16.));
        assert!(normal.cuenta && normal.categoria && !normal.estado);

        let grande = ColumnasVisibles::desde_ancho(px(1120.), px(24.));
        assert!(!grande.cuenta && !grande.categoria && !grande.estado);

        let amplia = ColumnasVisibles::desde_ancho(px(1920.), px(24.));
        assert!(amplia.cuenta && amplia.categoria && amplia.estado);
    }
}
