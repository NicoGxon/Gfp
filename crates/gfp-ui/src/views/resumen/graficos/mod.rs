mod barras;
mod dona;

#[cfg(test)]
mod tests;

use gfp_config::FormatoNumero;
use gfp_dominio::entidades::ResumenFinanciero;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use super::panel;
use crate::format::formatear_periodo;

#[cfg(test)]
use crate::format::formatear_escala_monetaria as escala;
#[cfg(test)]
use self::dona::agrupar;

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
        .child(
            panel("Ingresos y gastos", rango, rems(30.), cx)
                .flex_grow(2.)
                .child(barras::render(resumen, formato, cx)),
        )
        .child(
            panel("Gastos por categoría", mes, rems(15.), cx)
                .child(dona::render(resumen, formato, cx)),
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
