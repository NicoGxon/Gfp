use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{GastoPorCategoria, ResumenFinanciero};
use gpui_kit::component::chart::PieChart;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{marca, vacio};
use crate::format::{
    formatear_dinero, formatear_escala_monetaria, formatear_monto_editable,
    formatear_porcentaje_decimal,
};

/// El dominio ya ordena los gastos de mayor a menor. Los gastos sin categoría
/// se mantienen visibles aunque no estén entre los cinco primeros.
pub(super) fn agrupar(gastos: &[GastoPorCategoria]) -> Vec<(&str, i64)> {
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

pub(super) fn render(resumen: &ResumenFinanciero, formato: FormatoNumero, cx: &App) -> Div {
    let total: i64 = resumen
        .gastos_por_categoria
        .iter()
        .fold(0i64, |acc, g| acc.saturating_add(g.monto));
    if total <= 0 {
        return vacio("Sin gastos en el mes seleccionado.", cx);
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
            porcentaje: formatear_porcentaje_decimal(
                monto as f64 / total as f64 * 100.,
                formato,
                false,
            )
            .into(),
            color,
        })
        .collect();
    let leyenda = v_flex()
        .debug_selector(|| "leyenda-gastos".into())
        .min_w_0()
        .flex_grow(1.)
        .flex_basis(rems(9.5))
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
                .when(largo > 9, |el| el.text_sm())
                .when(largo > 11, |el| el.text_xs())
                .child(if largo > 13 {
                    formatear_escala_monetaria(total, moneda.decimales, formato)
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
                .size(rems(10.5))
                .max_w_full()
                .child(centro)
                .child(grafico),
        )
        .child(leyenda)
}
