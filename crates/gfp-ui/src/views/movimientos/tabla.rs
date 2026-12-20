use gfp_dominio::entidades::Movimiento;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::components::escala::ancho_en_rems;
use crate::components::list::radio_interior_tabla;
use crate::components::{EmptyState, RowActions};
use crate::store::AppStore;

use super::detalle::abrir_dialog_detalle;
use super::formulario::{abrir_dialog_eliminar_movimiento, abrir_dialog_movimiento};

#[derive(Clone)]
pub(super) struct FilaMovimiento {
    pub(super) movimiento: Movimiento,
    pub(super) fecha: String,
    pub(super) descripcion: String,
    pub(super) subtitulo_deuda: Option<String>,
    pub(super) cuenta: String,
    pub(super) categoria: String,
    pub(super) monto: String,
}

const ANCHO_FECHA: Rems = rems(6.25);
const ANCHO_CUENTA: Rems = rems(7.5);
const ANCHO_CATEGORIA: Rems = rems(7.25);
const ANCHO_TIPO: Rems = rems(6.75);
const ANCHO_ESTADO: Rems = rems(6.5);
const ANCHO_MONTO: Rems = rems(10.5);
const ANCHO_ACCIONES: Rems = rems(4.25);

// El ancho útil ya excluye la barra lateral y el padding exterior.
// Se reservan 7 rem mínimos para descripción, padding horizontal, bordes y huecos entre celdas.
const HUECO: f32 = 0.75;
const MIN_SIN_FECHA: f32 =
    7.0 + 2.125 + 3.0 * HUECO + ANCHO_TIPO.0 + ANCHO_MONTO.0 + ANCHO_ACCIONES.0;
const MIN_FECHA: f32 = MIN_SIN_FECHA + HUECO + ANCHO_FECHA.0;
const MIN_CUENTA: f32 = MIN_FECHA + 3.0 + HUECO + ANCHO_CUENTA.0;
const MIN_CATEGORIA: f32 = MIN_CUENTA + HUECO + ANCHO_CATEGORIA.0;
const MIN_ESTADO: f32 = MIN_CATEGORIA + HUECO + ANCHO_ESTADO.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ColumnasVisibles {
    pub(super) fecha: bool,
    pub(super) cuenta: bool,
    pub(super) categoria: bool,
    pub(super) estado: bool,
}

impl ColumnasVisibles {
    pub(super) fn desde_ancho(ancho: Pixels, rem: Pixels) -> Self {
        let rems_disponibles = ancho_en_rems(ancho, rem);
        Self {
            fecha: rems_disponibles >= MIN_FECHA,
            cuenta: rems_disponibles >= MIN_CUENTA,
            categoria: rems_disponibles >= MIN_CATEGORIA,
            estado: rems_disponibles >= MIN_ESTADO,
        }
    }
}

pub(super) fn render_tabla_movimientos(
    store: Entity<AppStore>,
    filas: Vec<FilaMovimiento>,
    cols: ColumnasVisibles,
    hay_filtros_activos: bool,
    cx: &App,
) -> AnyElement {
    if filas.is_empty() {
        let mensaje = if store.read(cx).cuentas().is_empty() {
            "Crea una cuenta en Cuentas para registrar tu primer movimiento."
        } else if hay_filtros_activos {
            "No hay movimientos que coincidan con los filtros activos. Ajusta los filtros o usa «Limpiar filtros»."
        } else {
            "Aún no hay movimientos registrados. Usa «Nuevo movimiento» para comenzar."
        };
        return EmptyState::new(mensaje).into_any_element();
    }

    let theme = cx.theme();
    let total = filas.len();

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
                    .map(|(idx, fila)| {
                        render_fila_movimiento(
                            store.clone(),
                            idx,
                            idx + 1 == total,
                            fila,
                            cols,
                            cx,
                        )
                    }),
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
        .when(cols.fecha, |el| el.child(celda_fija(ANCHO_FECHA, "Fecha")))
        .child(
            celda_flexible("Descripción").debug_selector(|| "mov-descripcion".into()),
        )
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
        .child(
            celda_fija(ANCHO_ACCIONES, "")
                .debug_selector(|| "mov-acciones".into())
                .text_right(),
        )
}

fn render_fila_movimiento(
    store: Entity<AppStore>,
    idx: usize,
    ultima: bool,
    fila: FilaMovimiento,
    cols: ColumnasVisibles,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let mov_id = fila.movimiento.id;
    let mov_editar = fila.movimiento.clone();
    let mov_eliminar = fila.movimiento.clone();
    let fila_detalle = fila.clone();
    let store_detalle = store.clone();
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
        .when(ultima, |el| el.rounded_b(radio_interior_tabla(cx)))
        .hover(|s| s.bg(theme.secondary))
        .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
        .on_click(move |_, window, cx| {
            abrir_dialog_detalle(store_detalle.clone(), fila_detalle.clone(), window, cx);
        })
        .when(cols.fecha, |el| {
            el.child(
                celda_fija(ANCHO_FECHA, fila.fecha.clone())
                    .font_family(theme.mono_font_family.clone())
                    .text_color(theme.muted_foreground),
            )
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_medium()
                        .text_color(theme.foreground)
                        .child(fila.descripcion),
                )
                .when_some(fila.subtitulo_deuda, |el, texto| {
                    el.child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(texto),
                    )
                })
                .when(!cols.fecha, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .font_family(theme.mono_font_family.clone())
                            .text_color(theme.muted_foreground)
                            .child(fila.fecha),
                    )
                }),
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

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::ColumnasVisibles;

    #[test]
    fn columnas_visibles_se_adaptan_al_ancho_util_y_tamano_de_fuente() {
        let compacta = ColumnasVisibles::desde_ancho(px(540.), px(18.));
        assert!(!compacta.fecha && !compacta.cuenta && !compacta.categoria && !compacta.estado);

        let media = ColumnasVisibles::desde_ancho(px(885.), px(18.));
        assert!(media.fecha && !media.cuenta && !media.categoria && !media.estado);

        let amplia = ColumnasVisibles::desde_ancho(px(1116.), px(18.));
        assert!(amplia.fecha && amplia.cuenta && amplia.categoria && !amplia.estado);

        let fuente_grande = ColumnasVisibles::desde_ancho(px(1116.), px(24.));
        assert!(
            fuente_grande.fecha
                && !fuente_grande.cuenta
                && !fuente_grande.categoria
                && !fuente_grande.estado
        );

        let completa = ColumnasVisibles::desde_ancho(px(1250.), px(18.));
        assert!(completa.fecha && completa.cuenta && completa.categoria && completa.estado);
    }
}
