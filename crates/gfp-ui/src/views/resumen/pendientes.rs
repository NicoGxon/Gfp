use gfp_config::FormatoNumero;
use gfp_dominio::entidades::ResumenFinanciero;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::{FiltroMensual, FiltroMovimientos, ResumenEvent, ResumenView, fila_metrica, panel};
use crate::components::ButtonEtiquetaExt;
use crate::components::badges::color_diferencia_presupuesto;
use crate::format::formatear_diferencia_con_signo;

pub(super) fn render(
    resumen: &ResumenFinanciero,
    filtro: &FiltroMensual,
    formato: FormatoNumero,
    cx: &Context<ResumenView>,
) -> Div {
    let mes = filtro.etiqueta();
    let cantidad_pendientes = resumen.movimientos_pendientes;
    let subtitulo = match cantidad_pendientes {
        0 => format!("{mes} · Sin pendientes"),
        1 => format!("{mes} · 1 movimiento"),
        n => format!("{mes} · {n} movimientos"),
    };
    let ir_pendientes = ResumenEvent::IrAMovimientos(FiltroMovimientos {
        mes: filtro.clone(),
        solo_pendientes: true,
    });
    let boton_pendientes = Button::new("resumen-ir-pendientes")
        .debug_selector(|| "resumen-ir-pendientes".into())
        .outline()
        .small()
        .icon(IconName::ArrowLeftRight)
        .etiqueta("Ver pendientes")
        .disabled(cantidad_pendientes == 0)
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(ir_pendientes.clone())));

    panel("Pendientes del mes", subtitulo, rems(26.), cx)
        .child(cuerpo(resumen, formato, cx))
        .child(h_flex().justify_end().child(boton_pendientes))
}

fn cuerpo(resumen: &ResumenFinanciero, formato: FormatoNumero, cx: &App) -> Div {
    let tema = cx.theme();
    let importe = |monto| formatear_diferencia_con_signo(monto, &resumen.moneda, formato);
    let color = |monto| color_diferencia_presupuesto(monto, tema.foreground, cx);
    let proyectado = resumen.balance_proyectado;
    v_flex()
        .flex_grow(1.)
        .gap_2()
        .child(fila_metrica(
            "Balance real",
            importe(resumen.actividad().balance()),
            tema.foreground,
            cx,
        ))
        .child(fila_metrica(
            "Por cobrar",
            importe(resumen.por_cobrar),
            color(resumen.por_cobrar),
            cx,
        ))
        .child(fila_metrica(
            "Por pagar",
            importe(-resumen.por_pagar),
            color(-resumen.por_pagar),
            cx,
        ))
        .child(
            fila_metrica(
                "Balance proyectado",
                importe(proyectado),
                color(proyectado),
                cx,
            )
            .border_t_1()
            .border_color(tema.border)
            .pt_2(),
        )
}
