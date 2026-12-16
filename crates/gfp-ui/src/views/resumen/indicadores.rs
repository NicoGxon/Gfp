use gfp_config::FormatoNumero;
use gfp_dominio::entidades::ResumenFinanciero;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use crate::components::StatCard;
use crate::format::{formatear_diferencia_con_signo, formatear_dinero, formatear_periodo};

pub(super) fn situacion(resumen: &ResumenFinanciero, formato: FormatoNumero) -> impl IntoElement {
    let saldos = resumen.situacion;
    let dinero = |monto| formatear_dinero(monto, &resumen.moneda, formato);
    // Dos pares para pasar de cuatro a dos columnas sin dejar una tarjeta aislada.
    let par = || {
        h_flex()
            .items_stretch()
            .min_w_0()
            .flex_grow(1.)
            .flex_basis(rems(27.5))
            .flex_wrap()
            .gap_4()
    };
    h_flex()
        .items_stretch()
        .w_full()
        .flex_wrap()
        .gap_4()
        .child(
            par()
                .child(
                    StatCard::new("Disponible", dinero(saldos.disponible))
                        .destacado()
                        .icon(IconName::Wallet),
                )
                .child(
                    StatCard::new("Inversiones", dinero(saldos.inversiones))
                        .icon(IconName::TrendingUp),
                ),
        )
        .child(
            par()
                .child(StatCard::new("Deudas", dinero(saldos.deudas)).icon(IconName::CreditCard))
                .child(
                    StatCard::new("Patrimonio neto", dinero(saldos.patrimonio))
                        .icon(IconName::Landmark),
                ),
        )
}

/// A diferencia de la ejecución de un presupuesto, el ahorro y las variaciones admiten negativos.
pub(super) fn porcentaje(valor: f64, formato: FormatoNumero, con_signo: bool) -> String {
    let (_, decimal) = formato.separadores();
    let cifra = format!("{:.1}", valor.abs());
    let cifra = cifra.strip_suffix(".0").unwrap_or(&cifra);
    let signo = if valor < 0.0 {
        "-"
    } else if con_signo && valor > 0.0 {
        "+"
    } else {
        ""
    };
    if cifra == "0" && valor != 0.0 {
        return if valor < 0.0 {
            format!("> -0{decimal}1 %")
        } else {
            format!("< 0{decimal}1 %")
        };
    }
    format!("{signo}{} %", cifra.replace('.', &decimal.to_string()))
}

fn con_variacion(
    tarjeta: StatCard,
    variacion: Option<f64>,
    es_gasto: bool,
    formato: FormatoNumero,
    cx: &App,
) -> StatCard {
    match variacion {
        None => tarjeta.hint("Sin base de comparación"),
        Some(0.0) => tarjeta.hint("Sin cambios"),
        Some(valor) => {
            let favorable = if es_gasto { valor < 0.0 } else { valor > 0.0 };
            let color = if favorable {
                cx.theme().success
            } else {
                cx.theme().danger
            };
            tarjeta
                .hint(porcentaje(valor, formato, true))
                .hint_color(color)
        }
    }
}

pub(super) fn actividad(
    resumen: &ResumenFinanciero,
    formato: FormatoNumero,
    cx: &App,
) -> impl IntoElement {
    let actividad = resumen.actividad();
    let comparacion = resumen.comparacion;
    let anterior = formatear_periodo(comparacion.anterior.periodo);
    let referencia = match comparacion.hasta_dia {
        Some(dia) => {
            format!("Variación de ingresos y gastos frente a {anterior} · hasta el día {dia}")
        }
        None => format!("Variación de ingresos y gastos frente a {anterior}"),
    };
    let moneda = &resumen.moneda;
    let ingresos = StatCard::new(
        "Ingresos",
        formatear_dinero(actividad.ingresos, moneda, formato),
    )
    .icon(IconName::ArrowDownLeft);
    let gastos = StatCard::new(
        "Gastos",
        formatear_dinero(actividad.gastos, moneda, formato),
    )
    .icon(IconName::ArrowUpRight);
    let ahorro = match actividad.tasa_ahorro() {
        Some(tasa) => format!("Tasa de ahorro: {}", porcentaje(tasa, formato, false)),
        None => "Tasa de ahorro: sin ingresos".to_string(),
    };
    let balance = StatCard::new(
        "Balance",
        formatear_diferencia_con_signo(actividad.balance(), moneda, formato),
    )
    .icon(IconName::Scale)
    .destacado()
    .hint(ahorro);

    v_flex()
        .gap_2()
        .child(
            h_flex()
                .items_stretch()
                .w_full()
                .flex_wrap()
                .gap_4()
                .child(con_variacion(
                    ingresos,
                    comparacion.variacion_ingresos(),
                    false,
                    formato,
                    cx,
                ))
                .child(con_variacion(
                    gastos,
                    comparacion.variacion_gastos(),
                    true,
                    formato,
                    cx,
                ))
                .child(balance),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(referencia),
        )
}

#[cfg(test)]
mod tests {
    use super::{FormatoNumero, porcentaje};

    #[test]
    fn porcentajes_respetan_signo_y_formato_incluso_con_deficit() {
        let coma = FormatoNumero::ComaDecimal;
        assert_eq!(porcentaje(-12.5, coma, false), "-12,5 %");
        assert_eq!(porcentaje(30.0, coma, false), "30 %");
        assert_eq!(porcentaje(0.0, coma, true), "0 %");
        assert_eq!(porcentaje(8.5, FormatoNumero::PuntoDecimal, true), "+8.5 %");
    }
}
