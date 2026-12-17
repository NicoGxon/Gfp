use gfp_config::FormatoNumero;
use gfp_dominio::entidades::ResumenFinanciero;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{marca, vacio};
use crate::format::{formatear_dinero, formatear_escala_monetaria, formatear_periodo, nombre_mes};

pub(super) fn render(resumen: &ResumenFinanciero, formato: FormatoNumero, cx: &App) -> Div {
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
        .child(formatear_escala_monetaria(
            maximo,
            moneda.decimales,
            formato,
        ))
        .when(maximo % 2 == 0, |el| {
            el.child(formatear_escala_monetaria(
                maximo / 2,
                moneda.decimales,
                formato,
            ))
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
