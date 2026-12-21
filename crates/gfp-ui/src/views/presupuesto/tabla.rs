use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    Dinero, DireccionFlujo, EstadoEjecucionPresupuesto, EstadoPartidaPresupuesto, Moneda,
    PeriodoMensual, Presupuesto, TotalesFlujoPresupuesto,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, Size, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::{ButtonEtiquetaExt, RowActions};
use crate::components::badges::{
    barra_progreso_presupuesto, color_diferencia_presupuesto, tag_estado_presupuesto, tag_flujo,
};
use crate::components::escala::ancho_en_rems;
use crate::components::list::radio_interior_tabla;
use crate::format::{formatear_diferencia_con_signo, formatear_dinero, formatear_porcentaje};
use crate::store::AppStore;

use super::formulario::{abrir_dialog_eliminar_presupuesto, abrir_dialog_presupuesto};

const ANCHO_PRESUPUESTADO: Rems = rems(9.5);
const ANCHO_REAL: Rems = rems(9.5);
const ANCHO_DIFERENCIA: Rems = rems(9.5);
const ANCHO_PROGRESO: Rems = rems(12.5);
const ANCHO_ACCIONES: Rems = rems(5.25);

// El ancho disponible ya excluye el panel lateral y el espacio de la barra de scroll.
// Se reservan 8 rem para categoría, los dos bordes, el padding y los huecos entre celdas.
const HUECO: f32 = 0.75;
const MIN_BASE: f32 =
    8.0 + 2.25 + 3.0 * HUECO + ANCHO_ACCIONES.0 + ANCHO_PRESUPUESTADO.0 + ANCHO_REAL.0;
const MIN_DIFERENCIA: f32 = MIN_BASE + HUECO + ANCHO_DIFERENCIA.0;
const MIN_PROGRESO: f32 = MIN_DIFERENCIA + HUECO + ANCHO_PROGRESO.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ColumnasPresupuesto {
    importes: bool,
    diferencia: bool,
    progreso: bool,
}

impl ColumnasPresupuesto {
    pub(super) fn desde_ancho(ancho: Pixels, rem: Pixels) -> Self {
        let disponible = ancho_en_rems(ancho, rem);
        Self {
            importes: disponible >= MIN_BASE,
            diferencia: disponible >= MIN_DIFERENCIA,
            progreso: disponible >= MIN_PROGRESO,
        }
    }
}

pub(super) struct ContextoTablaPresupuesto<'a> {
    pub(super) store: Entity<AppStore>,
    pub(super) periodo: PeriodoMensual,
    pub(super) moneda: &'a Moneda,
    pub(super) formato: FormatoNumero,
    pub(super) columnas: ColumnasPresupuesto,
}

struct CeldasFilaPresupuesto {
    categoria: AnyElement,
    presupuestado: AnyElement,
    real: AnyElement,
    diferencia: AnyElement,
    progreso: AnyElement,
    acciones: AnyElement,
}

/// Comparte el esquema de columnas entre cabecera, partidas normales y fila «Sin categoría».
fn fila_columnas(cols: ColumnasPresupuesto, celdas: CeldasFilaPresupuesto) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .gap_3()
        .px_4()
        .child(celdas.categoria)
        .when(cols.importes, |el| {
            el.child(celdas.presupuestado).child(celdas.real)
        })
        .when(cols.diferencia, |el| el.child(celdas.diferencia))
        .when(cols.progreso, |el| el.child(celdas.progreso))
        .child(celdas.acciones)
}

fn celda_cabecera(ancho: Rems, texto: &'static str, derecha: bool) -> Div {
    div()
        .w(ancho)
        .flex_shrink_0()
        .when(derecha, |el| el.text_right())
        .child(texto)
}

fn celda_importe(
    ancho: Rems,
    texto: impl Into<SharedString>,
    color: Hsla,
    negrita: bool,
    cx: &App,
) -> Div {
    div()
        .w(ancho)
        .flex_shrink_0()
        .text_right()
        .text_sm()
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(color)
        .when(negrita, |el| el.font_semibold())
        .child(texto.into())
}

pub(super) fn render_seccion_flujo(
    ctx: &ContextoTablaPresupuesto<'_>,
    titulo: &'static str,
    flujo: DireccionFlujo,
    partidas: Vec<EstadoPartidaPresupuesto>,
    totales: &TotalesFlujoPresupuesto,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let num_filas = partidas.len() + usize::from(totales.sin_categoria > 0);

    let subtotal_txt = if totales.presupuestado > 0 {
        format!(
            "{} / {}",
            formatear_dinero(totales.real, ctx.moneda, ctx.formato),
            formatear_dinero(totales.presupuestado, ctx.moneda, ctx.formato),
        )
    } else {
        format!(
            "Real: {}",
            formatear_dinero(totales.real, ctx.moneda, ctx.formato)
        )
    };

    let etiqueta_diferencia = match flujo {
        DireccionFlujo::Salida => "Disponible",
        DireccionFlujo::Entrada => "Diferencia",
    };

    let cabecera_tabla = fila_columnas(
        ctx.columnas,
        CeldasFilaPresupuesto {
            categoria: div()
                .debug_selector(|| "pres-categoria".into())
                .flex_1()
                .min_w_0()
                .truncate()
                .child("Categoría")
                .into_any_element(),
            presupuestado: celda_cabecera(ANCHO_PRESUPUESTADO, "Presupuestado", true)
                .into_any_element(),
            real: celda_cabecera(ANCHO_REAL, "Real", true).into_any_element(),
            diferencia: celda_cabecera(ANCHO_DIFERENCIA, etiqueta_diferencia, true)
                .into_any_element(),
            progreso: celda_cabecera(ANCHO_PROGRESO, "Ejecución", false).into_any_element(),
            acciones: celda_cabecera(ANCHO_ACCIONES, "Acciones", true)
                .debug_selector(|| "pres-acciones".into())
                .into_any_element(),
        },
    )
    .py_2()
    .rounded_t(radio_interior_tabla(cx))
    .bg(theme.secondary)
    .text_xs()
    .font_semibold()
    .text_color(theme.muted_foreground);

    let mut filas_elementos: Vec<AnyElement> = partidas
        .into_iter()
        .enumerate()
        .map(|(idx, partida)| render_fila_partida(ctx, partida, idx + 1 == num_filas, cx))
        .collect();

    if totales.sin_categoria > 0 {
        filas_elementos.push(render_fila_sin_categoria(
            ctx,
            &flujo,
            totales.sin_categoria,
            cx,
        ));
    }

    v_flex()
        .w_full()
        .min_w_0()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_base().font_semibold().child(titulo))
                        .child(tag_flujo(&flujo))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("({})", num_filas)),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.muted_foreground)
                        .child(subtotal_txt),
                ),
        )
        .child(
            v_flex()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .overflow_hidden()
                .child(cabecera_tabla)
                .children(filas_elementos),
        )
        .into_any_element()
}

fn render_fila_partida(
    ctx: &ContextoTablaPresupuesto<'_>,
    partida: EstadoPartidaPresupuesto,
    ultima: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let estado = partida.estado();
    let porcentaje = partida.porcentaje_ejecucion();
    let diferencia = partida.diferencia();
    let flujo = partida.categoria.tipo.clone();

    let presupuestado_txt = if partida.tiene_presupuesto() {
        formatear_dinero(partida.presupuestado, ctx.moneda, ctx.formato)
    } else {
        "—".to_string()
    };
    let real_txt = formatear_dinero(partida.real, ctx.moneda, ctx.formato);
    let diferencia_txt = if partida.tiene_presupuesto() {
        formatear_diferencia_con_signo(diferencia, ctx.moneda, ctx.formato)
    } else {
        "—".to_string()
    };
    let color_diferencia = if partida.tiene_presupuesto() {
        color_diferencia_presupuesto(diferencia, theme.foreground, cx)
    } else {
        theme.muted_foreground
    };

    let acciones = if let Some(pres_id) = partida.presupuesto_id {
        let presupuesto_editar = Presupuesto {
            id: pres_id,
            periodo: ctx.periodo,
            categoria_id: partida.categoria.id,
            monto: Dinero {
                monto: partida.presupuestado,
                moneda: ctx.moneda.clone(),
            },
        };
        let store_editar = ctx.store.clone();
        let store_eliminar = ctx.store.clone();
        let moneda_editar = ctx.moneda.clone();
        let periodo = ctx.periodo;
        let nombre_eliminar = partida.categoria.nombre.clone();

        RowActions::new("pres", pres_id.0 as usize)
            .on_edit(move |window, cx| {
                abrir_dialog_presupuesto(
                    store_editar.clone(),
                    periodo,
                    moneda_editar.clone(),
                    Some(presupuesto_editar.clone()),
                    None,
                    window,
                    cx,
                );
            })
            .on_delete(move |window, cx| {
                abrir_dialog_eliminar_presupuesto(
                    store_eliminar.clone(),
                    pres_id,
                    nombre_eliminar.clone(),
                    periodo,
                    window,
                    cx,
                );
            })
            .into_any_element()
    } else {
        let cat_id = partida.categoria.id;
        let store_asignar = ctx.store.clone();
        let moneda_asignar = ctx.moneda.clone();
        let periodo = ctx.periodo;
        Button::new(("pres-asignar-cat", cat_id.0 as usize))
            .outline()
            .xsmall()
            .etiqueta_con_tamano("Asignar", Size::XSmall)
            .on_click(move |_, window, cx| {
                abrir_dialog_presupuesto(
                    store_asignar.clone(),
                    periodo,
                    moneda_asignar.clone(),
                    None,
                    Some(cat_id),
                    window,
                    cx,
                );
            })
            .into_any_element()
    };

    let color_presupuestado = if partida.tiene_presupuesto() {
        theme.foreground
    } else {
        theme.muted_foreground
    };

    fila_columnas(
        ctx.columnas,
        CeldasFilaPresupuesto {
            categoria: v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(partida.categoria.nombre.clone()),
                )
                .when(!ctx.columnas.importes, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!("Presupuestado: {presupuestado_txt}")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .child(format!("Real: {real_txt}")),
                    )
                })
                .when(!ctx.columnas.progreso, |el| {
                    el.child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(tag_estado_presupuesto(estado, &flujo))
                            .when_some(porcentaje, |row, pct| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .child(formatear_porcentaje(pct)),
                                )
                            }),
                    )
                })
                .into_any_element(),
            presupuestado: celda_importe(
                ANCHO_PRESUPUESTADO,
                presupuestado_txt,
                color_presupuestado,
                false,
                cx,
            )
            .into_any_element(),
            real: celda_importe(ANCHO_REAL, real_txt, theme.foreground, true, cx)
                .into_any_element(),
            diferencia: celda_importe(
                ANCHO_DIFERENCIA,
                diferencia_txt,
                color_diferencia,
                false,
                cx,
            )
            .into_any_element(),
            progreso: v_flex()
                .w(ANCHO_PROGRESO)
                .flex_shrink_0()
                .gap_1()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(tag_estado_presupuesto(estado, &flujo))
                        .when_some(porcentaje, |row, pct| {
                            row.child(
                                div()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(formatear_porcentaje(pct)),
                            )
                        }),
                )
                .when(partida.tiene_presupuesto(), |col| {
                    col.child(barra_progreso_presupuesto(porcentaje, estado, cx))
                })
                .into_any_element(),
            acciones: h_flex()
                .w(ANCHO_ACCIONES)
                .flex_shrink_0()
                .justify_end()
                .child(acciones)
                .into_any_element(),
        },
    )
    .py_3()
    .border_t_1()
    .border_color(theme.border)
    .when(ultima, |el| el.rounded_b(radio_interior_tabla(cx)))
    .hover(|el| el.bg(theme.secondary))
    .into_any_element()
}

fn render_fila_sin_categoria(
    ctx: &ContextoTablaPresupuesto<'_>,
    flujo: &DireccionFlujo,
    monto_real: i64,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let estado = EstadoEjecucionPresupuesto::SinPresupuesto;
    let real_txt = formatear_dinero(monto_real, ctx.moneda, ctx.formato);

    fila_columnas(
        ctx.columnas,
        CeldasFilaPresupuesto {
            categoria: v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.muted_foreground)
                        .child("Sin categoría"),
                )
                .child(div().text_xs().text_color(theme.muted_foreground).child(
                    if ctx.columnas.importes {
                        "Movimientos completados sin categoría asignada".to_owned()
                    } else {
                        format!("Real: {real_txt}")
                    },
                ))
                .into_any_element(),
            presupuestado: celda_importe(
                ANCHO_PRESUPUESTADO,
                "—",
                theme.muted_foreground,
                false,
                cx,
            )
            .into_any_element(),
            real: celda_importe(ANCHO_REAL, real_txt, theme.foreground, true, cx)
                .into_any_element(),
            diferencia: celda_importe(ANCHO_DIFERENCIA, "—", theme.muted_foreground, false, cx)
                .into_any_element(),
            progreso: div()
                .w(ANCHO_PROGRESO)
                .flex_shrink_0()
                .child(tag_estado_presupuesto(estado, flujo))
                .into_any_element(),
            acciones: div().w(ANCHO_ACCIONES).flex_shrink_0().into_any_element(),
        },
    )
    .py_3()
    .border_t_1()
    .border_color(theme.border)
    .rounded_b(radio_interior_tabla(cx))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::ColumnasPresupuesto;

    #[test]
    fn columnas_presupuesto_se_adaptan_al_ancho_disponible() {
        let compacta = ColumnasPresupuesto::desde_ancho(px(510.), px(18.));
        assert!(!compacta.importes);

        let estrecha = ColumnasPresupuesto::desde_ancho(px(700.), px(18.));
        assert!(estrecha.importes);
        assert!(!estrecha.diferencia);
        assert!(!estrecha.progreso);

        let media = ColumnasPresupuesto::desde_ancho(px(867.), px(18.));
        assert!(media.diferencia);
        assert!(!media.progreso);

        let amplia = ColumnasPresupuesto::desde_ancho(px(1098.), px(18.));
        assert!(amplia.diferencia);
        assert!(amplia.progreso);

        let fuente_grande = ColumnasPresupuesto::desde_ancho(px(1098.), px(24.));
        assert!(fuente_grande.importes);
        assert!(!fuente_grande.diferencia);
        assert!(!fuente_grande.progreso);
    }
}
