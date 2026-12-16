use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{GastoPorCategoria, ResumenFinanciero};
use gpui_kit::component::chart::PieChart;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::indicadores::porcentaje;
use crate::format::{formatear_dinero, formatear_monto_editable, formatear_periodo, nombre_mes};

pub(super) fn render(resumen: &ResumenFinanciero, formato: FormatoNumero, cx: &App) -> Div {
    let periodo = resumen.actividad().periodo;
    let inicio = resumen.historico[0].periodo;
    let codigo = &resumen.moneda.codigo;
    let rango = format!(
        "{} – {} · {codigo}",
        formatear_periodo(inicio),
        formatear_periodo(periodo)
    );
    let mes = format!("{} · {codigo}", formatear_periodo(periodo));
    h_flex()
        .w_full()
        .flex_wrap()
        .items_stretch()
        .gap_4()
        .child(panel("Ingresos y gastos", rango, rems(20.), cx).child(barras(resumen, formato, cx)))
        .child(panel("Gastos por categoría", mes, rems(26.), cx).child(dona(resumen, formato, cx)))
}

fn panel(titulo: &'static str, subtitulo: String, base: Rems, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .debug_selector(move || titulo.into())
        .min_w_0()
        .flex_basis(base)
        .flex_grow(1.)
        .gap_3()
        .p_4()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            v_flex()
                .gap_1()
                .child(div().font_semibold().child(titulo))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(subtitulo),
                ),
        )
}

fn vacio(mensaje: &'static str, cx: &App) -> Div {
    v_flex()
        .flex_1()
        .min_h(rems(6.))
        .items_center()
        .justify_center()
        .text_sm()
        .text_center()
        .text_color(cx.theme().muted_foreground)
        .child(mensaje)
}

fn marca(color: Hsla) -> Div {
    div()
        .size(rems(0.625))
        .flex_shrink_0()
        .rounded_full()
        .bg(color)
}

// Solo se abrevia la escala. El detalle siempre usa el importe original en unidades mínimas.
fn escala(monto: i64, decimales: u8, formato: FormatoNumero) -> String {
    let valor = monto as f64 / 10_f64.powi(i32::from(decimales));
    for (unidad, sufijo) in [(1e12, "B"), (1e9, "mil M"), (1e6, "M"), (1e3, "mil")] {
        if valor >= unidad {
            let texto = format!("{:.1}", valor / unidad);
            let cifra = texto.strip_suffix(".0").unwrap_or(&texto);
            return format!(
                "{} {sufijo}",
                cifra.replace('.', &formato.separadores().1.to_string())
            );
        }
    }
    formatear_monto_editable(monto, decimales, formato)
}

fn barras(resumen: &ResumenFinanciero, formato: FormatoNumero, cx: &App) -> Div {
    let maximo = resumen
        .historico
        .iter()
        .map(|a| a.ingresos.max(a.gastos))
        .max()
        .unwrap_or(0);
    if maximo == 0 {
        return vacio(
            "Sin ingresos ni gastos completados en estos seis meses.",
            cx,
        );
    }
    let tema = cx.theme();
    let moneda = &resumen.moneda;
    let dinero = |monto| formatear_dinero(monto, moneda, formato);
    let alto = rems(10.);
    let barra = |mes: usize, serie: &'static str, monto: i64, color: Hsla| {
        div()
            .debug_selector(move || format!("barra-{serie}-{mes}"))
            .w(relative(0.32))
            .max_w(rems(1.5))
            .h(relative((monto as f64 / maximo as f64) as f32))
            .rounded_t(rems(0.18))
            .bg(color)
    };
    // Un grupo por mes mantiene las dos series en la misma escala, incluso con meses a cero.
    let grupos = resumen.historico.iter().enumerate().map(|(i, actividad)| {
        let periodo = actividad.periodo;
        let mes: String = nombre_mes(periodo.mes()).chars().take(3).collect();
        let detalle = format!(
            "{}\nIngresos: {}\nGastos: {}\nBalance: {}",
            formatear_periodo(periodo),
            dinero(actividad.ingresos),
            dinero(actividad.gastos),
            dinero(actividad.balance())
        );
        v_flex()
            .id(("resumen-mes", i))
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .debug_selector(move || format!("resumen-mes-{i}"))
            .rounded(tema.radius)
            .hover(|el| el.bg(tema.secondary.opacity(0.5)))
            .tooltip(move |window, cx| Tooltip::new(detalle.clone()).build(window, cx))
            .child(
                h_flex()
                    .w_full()
                    .h(alto)
                    .items_end()
                    .justify_center()
                    .gap_0p5()
                    .child(barra(i, "ingresos", actividad.ingresos, tema.success))
                    .child(barra(i, "gastos", actividad.gastos, tema.danger)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(tema.muted_foreground)
                    .when(periodo == resumen.actividad().periodo, |el| {
                        el.font_semibold().text_color(tema.foreground)
                    })
                    .child(mes),
            )
    });
    let eje = v_flex()
        .h(alto)
        .justify_between()
        .items_end()
        .text_xs()
        .text_color(tema.muted_foreground)
        .child(escala(maximo, moneda.decimales, formato))
        .when(maximo % 2 == 0, |el| {
            el.child(escala(maximo / 2, moneda.decimales, formato))
        })
        .child("0");
    let lineas = v_flex()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(alto)
        .justify_between()
        .children((0..=4).map(|_| div().w_full().border_t_1().border_color(tema.border)));
    v_flex()
        .flex_1()
        .justify_center()
        .gap_4()
        .child(
            h_flex().w_full().items_start().gap_2().child(eje).child(
                h_flex()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(lineas)
                    .children(grupos),
            ),
        )
        .child(
            h_flex()
                .flex_wrap()
                .justify_center()
                .gap_4()
                .text_xs()
                .child(
                    h_flex()
                        .gap_2()
                        .child(marca(tema.success))
                        .child("Ingresos"),
                )
                .child(h_flex().gap_2().child(marca(tema.danger)).child("Gastos")),
        )
}

/// El dominio ya ordena los gastos de mayor a menor. Los gastos sin categoría
/// se mantienen visibles aunque no estén entre los cinco primeros.
fn agrupar(gastos: &[GastoPorCategoria]) -> Vec<(&str, i64)> {
    let mut grupos = Vec::new();
    let mut otros = 0;
    let mut sin_categoria = 0;
    for gasto in gastos {
        match &gasto.categoria {
            Some(c) if grupos.len() < 5 => grupos.push((c.nombre.as_str(), gasto.monto)),
            Some(_) => otros += gasto.monto,
            None => sin_categoria += gasto.monto,
        }
    }
    if otros > 0 {
        grupos.push(("Otros", otros));
    }
    if sin_categoria > 0 {
        grupos.push(("Sin categoría", sin_categoria));
    }
    grupos
}

struct Sector {
    nombre: SharedString,
    monto: i64,
    importe: SharedString,
    porcentaje: SharedString,
    color: Hsla,
}

fn dona(resumen: &ResumenFinanciero, formato: FormatoNumero, cx: &App) -> Div {
    let total = resumen.actividad().gastos;
    if total == 0 {
        return vacio("Sin gastos completados en el mes seleccionado.", cx);
    }
    let tema = cx.theme();
    let moneda = &resumen.moneda;
    let colores = [
        tema.primary,
        tema.info,
        tema.success,
        tema.danger,
        tema.chart_5,
        tema.warning,
        tema.muted_foreground,
    ];
    let sectores: Vec<_> = agrupar(&resumen.gastos_por_categoria)
        .into_iter()
        .zip(colores)
        .map(|((nombre, monto), color)| Sector {
            nombre: nombre.to_string().into(),
            monto,
            importe: formatear_dinero(monto, moneda, formato).into(),
            porcentaje: porcentaje(monto as f64 / total as f64 * 100., formato, false).into(),
            color,
        })
        .collect();
    let leyenda = v_flex()
        .debug_selector(|| "leyenda-gastos".into())
        .min_w_0()
        .flex_grow(1.)
        .flex_basis(rems(11.))
        .gap_2()
        .children(sectores.iter().enumerate().map(|(i, sector)| {
            let detalle = format!(
                "{} · {} ({})",
                sector.nombre, sector.importe, sector.porcentaje
            );
            v_flex()
                .id(("gasto-categoria", i))
                .min_w_0()
                .text_xs()
                .tooltip(move |window, cx| Tooltip::new(detalle.clone()).build(window, cx))
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(marca(sector.color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_medium()
                                .child(sector.nombre.clone()),
                        )
                        .child(div().flex_shrink_0().child(sector.porcentaje.clone())),
                )
                .child(
                    div()
                        .pl(rems(1.125))
                        .text_color(tema.muted_foreground)
                        .font_family(tema.mono_font_family.clone())
                        .child(sector.importe.clone()),
                )
        }));
    let importe = formatear_monto_editable(total, moneda.decimales, formato);
    let largo = importe.chars().count();
    let centro = v_flex()
        .absolute()
        .inset_0()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_xs()
                .text_color(tema.muted_foreground)
                .child("Total"),
        )
        .child(
            div()
                .font_semibold()
                .font_family(tema.mono_font_family.clone())
                .when(largo > 11, |el| el.text_sm())
                .when(largo > 13, |el| el.text_xs())
                .child(if largo > 15 {
                    escala(total, moneda.decimales, formato)
                } else {
                    importe
                }),
        )
        .child(
            div()
                .text_xs()
                .text_color(tema.muted_foreground)
                .child(moneda.codigo.clone()),
        );
    let grafico = PieChart::new(sectores)
        .id("resumen-dona-gastos")
        .accessibility_label(format!(
            "Gastos por categoría · {}",
            formatear_dinero(total, moneda, formato)
        ))
        .appear(false)
        .inner_radius_ratio(0.72)
        .value(|sector| sector.monto as f32)
        .color(|sector| sector.color)
        .tooltip_name(|sector| sector.nombre.clone())
        .tooltip_value(|sector, _, _| format!("{} ({})", sector.importe, sector.porcentaje).into());
    h_flex()
        .flex_1()
        .flex_wrap()
        .justify_center()
        .items_center()
        .gap_2()
        .child(
            div()
                .debug_selector(|| "resumen-dona".into())
                .relative()
                .size(rems(12.5))
                .max_w_full()
                .child(centro)
                .child(grafico),
        )
        .child(leyenda)
}

#[cfg(test)]
mod tests;
