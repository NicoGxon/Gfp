use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    DireccionFlujo, EstadoEjecucionPresupuesto, EstadoPartidaPresupuesto,
    ResumenPresupuestoMensual, TotalesFlujoPresupuesto,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::EmptyState;
use crate::components::badges::{
    barra_progreso_presupuesto, color_diferencia_presupuesto, tag_estado_presupuesto,
};
use crate::format::{
    formatear_diferencia_con_signo, formatear_dinero, formatear_periodo, formatear_porcentaje,
    mensaje_pendientes_excluidos, periodo_actual, resumen_meta_flujo,
};
use crate::store::AppStore;

use super::{ResumenEvent, ResumenView};

const MAX_CATEGORIAS_DESTACADAS: usize = 4;

pub(super) fn render_seccion_presupuesto(
    store_entity: &Entity<AppStore>,
    cx: &Context<ResumenView>,
) -> impl IntoElement {
    let store = store_entity.read(cx);
    let periodo = periodo_actual();
    let periodo_txt = formatear_periodo(periodo);
    let formato = store.formato_numero();
    let monedas_pres = store.monedas_con_presupuesto(periodo);

    let resumenes: Vec<ResumenPresupuestoMensual> = monedas_pres
        .iter()
        .map(|moneda| store.resumen_presupuesto_mensual(periodo, moneda))
        .collect();

    let accion_ir = Button::new("resumen-ir-presupuesto")
        .outline()
        .small()
        .icon(IconName::ChartPie)
        .label(if resumenes.is_empty() {
            "Configurar presupuesto"
        } else {
            "Ver presupuesto"
        })
        .on_click(cx.listener(|_, _, _, cx| {
            cx.emit(ResumenEvent::IrAPresupuesto);
        }));

    v_flex()
        .gap_3()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .child(format!("Presupuesto de {}", periodo_txt)),
                )
                .child(accion_ir),
        )
        .child(if resumenes.is_empty() {
            EmptyState::new(format!(
                "No hay un presupuesto definido para {}. Usa «Configurar presupuesto» para comparar tus finanzas reales del mes.",
                periodo_txt
            ))
            .into_any_element()
        } else {
            v_flex()
                .gap_4()
                .children(
                    resumenes
                        .iter()
                        .map(|resumen| render_tarjeta_presupuesto(resumen, formato, cx)),
                )
                .into_any_element()
        })
}

fn prioridad_partida(partida: &EstadoPartidaPresupuesto) -> (u8, i64, String) {
    let nivel = match (partida.estado(), &partida.categoria.tipo) {
        (EstadoEjecucionPresupuesto::Excedido, _) => 0,
        (EstadoEjecucionPresupuesto::Atencion, DireccionFlujo::Salida) => 1,
        (EstadoEjecucionPresupuesto::SinPresupuesto, DireccionFlujo::Salida) => 2,
        (EstadoEjecucionPresupuesto::Atencion, DireccionFlujo::Entrada) => 3,
        (EstadoEjecucionPresupuesto::EnRango, _) => 4,
        (EstadoEjecucionPresupuesto::SinPresupuesto, DireccionFlujo::Entrada) => 5,
    };
    let peso_pct = partida
        .porcentaje_ejecucion()
        .map(|p| -((p * 100.0) as i64))
        .unwrap_or(-partida.real);
    (nivel, peso_pct, partida.categoria.nombre.to_lowercase())
}

fn seleccionar_categorias_destacadas(
    partidas: &[EstadoPartidaPresupuesto],
    limite: usize,
) -> Vec<&EstadoPartidaPresupuesto> {
    let mut ordenadas: Vec<&EstadoPartidaPresupuesto> = partidas.iter().collect();
    ordenadas.sort_by_key(|p| prioridad_partida(p));
    ordenadas.truncate(limite);
    ordenadas
}

fn render_bloque_flujo(
    titulo: &'static str,
    flujo: DireccionFlujo,
    totales: &TotalesFlujoPresupuesto,
    resumen: &ResumenPresupuestoMensual,
    formato: FormatoNumero,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let moneda = &resumen.moneda;
    let porcentaje = totales.porcentaje_ejecucion();
    let estado = totales.estado(&flujo);
    let subtitulo = resumen_meta_flujo(totales, &flujo, moneda, formato, false);

    v_flex()
        .flex_1()
        .min_w(rems(13.5))
        .gap_2()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(theme.muted_foreground)
                        .child(titulo),
                )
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
        .child(
            div()
                .text_base()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(formatear_dinero(totales.real, moneda, formato)),
        )
        .when(totales.presupuestado > 0, |col| {
            col.child(barra_progreso_presupuesto(porcentaje, estado, cx))
        })
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(subtitulo),
        )
        .into_any_element()
}

fn render_tarjeta_presupuesto(
    resumen: &ResumenPresupuestoMensual,
    formato: FormatoNumero,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let moneda = &resumen.moneda;
    let destacadas = seleccionar_categorias_destacadas(&resumen.partidas, MAX_CATEGORIAS_DESTACADAS);

    let balance_real = resumen.balance_real();
    let balance_pres = resumen.balance_presupuestado();
    let dif_balance = resumen.diferencia_balance();
    let color_dif_balance = color_diferencia_presupuesto(dif_balance, theme.muted_foreground, cx);
    let aviso_pendientes =
        mensaje_pendientes_excluidos(resumen.movimientos_pendientes_excluidos, true);

    let bloque_balance = v_flex()
        .flex_1()
        .min_w(rems(13.5))
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child("Balance neto real"),
        )
        .child(
            div()
                .text_base()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(formatear_dinero(balance_real, moneda, formato)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_xs()
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "Proyectado: {}",
                            formatear_dinero(balance_pres, moneda, formato)
                        )),
                )
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .font_medium()
                        .text_color(color_dif_balance)
                        .child(format!(
                            "({})",
                            formatear_diferencia_con_signo(dif_balance, moneda, formato)
                        )),
                ),
        );

    v_flex()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .p_4()
        .gap_4()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(theme.foreground)
                                .child(format!("Real vs Presupuesto ({})", moneda.codigo)),
                        )
                        .when(resumen.gastos.presupuestado > 0, |row| {
                            row.child(tag_estado_presupuesto(
                                resumen.gastos.estado(&DireccionFlujo::Salida),
                                &DireccionFlujo::Salida,
                            ))
                        }),
                )
                .when_some(aviso_pendientes, |row, aviso| {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(aviso),
                    )
                }),
        )
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_start()
                .gap_6()
                .child(render_bloque_flujo(
                    "Gastos",
                    DireccionFlujo::Salida,
                    &resumen.gastos,
                    resumen,
                    formato,
                    cx,
                ))
                .child(render_bloque_flujo(
                    "Ingresos",
                    DireccionFlujo::Entrada,
                    &resumen.ingresos,
                    resumen,
                    formato,
                    cx,
                ))
                .child(bloque_balance),
        )
        .when(!destacadas.is_empty(), |card| {
            card.child(
                v_flex()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.muted_foreground)
                            .child("Seguimiento por categoría"),
                    )
                    .children(destacadas.into_iter().map(|partida| {
                        let estado = partida.estado();
                        let pct = partida.porcentaje_ejecucion();
                        let comparativa = if partida.tiene_presupuesto() {
                            format!(
                                "{} / {}",
                                formatear_dinero(partida.real, moneda, formato),
                                formatear_dinero(partida.presupuestado, moneda, formato)
                            )
                        } else {
                            formatear_dinero(partida.real, moneda, formato)
                        };

                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .py_1()
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_sm()
                                            .text_color(theme.foreground)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(partida.categoria.nombre.clone()),
                                    )
                                    .child(tag_estado_presupuesto(
                                        estado,
                                        &partida.categoria.tipo,
                                    )),
                            )
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(theme.mono_font_family.clone())
                                            .text_color(theme.foreground)
                                            .child(comparativa),
                                    )
                                    .when_some(pct, |row, p| {
                                        row.child(
                                            div()
                                                .min_w(rems(3.5))
                                                .text_right()
                                                .text_xs()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.muted_foreground)
                                                .child(formatear_porcentaje(p)),
                                        )
                                    }),
                            )
                    })),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{
        Categoria, CategoriaId, DireccionFlujo, EstadoPartidaPresupuesto, PresupuestoId,
    };

    use super::seleccionar_categorias_destacadas;

    fn partida(
        id: i64,
        nombre: &str,
        tipo: DireccionFlujo,
        presupuestado: i64,
        real: i64,
    ) -> EstadoPartidaPresupuesto {
        EstadoPartidaPresupuesto {
            presupuesto_id: (presupuestado > 0).then_some(PresupuestoId(id)),
            categoria: Categoria {
                id: CategoriaId(id),
                nombre: nombre.to_string(),
                tipo,
            },
            presupuestado,
            real,
        }
    }

    #[test]
    fn destacadas_priorizan_excedidas_y_cercanas_al_limite() {
        let partidas = vec![
            partida(1, "Salario", DireccionFlujo::Entrada, 300_000, 300_000),
            partida(2, "Transporte", DireccionFlujo::Salida, 20_000, 10_000),
            partida(3, "Servicios", DireccionFlujo::Salida, 30_000, 27_000),
            partida(4, "Alimentación", DireccionFlujo::Salida, 50_000, 62_000),
            partida(5, "Ocio", DireccionFlujo::Salida, 0, 8_000),
        ];

        let top = seleccionar_categorias_destacadas(&partidas, 4);
        let nombres: Vec<&str> = top.iter().map(|p| p.categoria.nombre.as_str()).collect();
        assert_eq!(
            nombres,
            vec!["Alimentación", "Servicios", "Ocio", "Salario"]
        );
    }
}
