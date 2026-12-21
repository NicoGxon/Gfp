use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    DireccionFlujo, EstadoPartidaPresupuesto, ResumenPresupuestoMensual,
};
use gfp_dominio::errores::ErrorFinanzas;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{FiltroMensual, ResumenEvent, ResumenView, fila_metrica, panel};
use crate::components::ButtonEtiquetaExt;
use crate::components::badges::{barra_progreso_presupuesto, color_diferencia_presupuesto};
use crate::components::form::error_banner;
use crate::format::{
    formatear_dinero, formatear_dinero_absoluto, formatear_porcentaje_decimal,
};

pub(super) fn render(
    presupuesto: &Result<ResumenPresupuestoMensual, ErrorFinanzas>,
    filtro: &FiltroMensual,
    formato: FormatoNumero,
    cx: &Context<ResumenView>,
) -> Div {
    let mes = filtro.etiqueta();
    let ir_presupuesto = ResumenEvent::IrAPresupuesto(filtro.clone());
    let etiqueta_presupuesto = match presupuesto {
        Ok(p) if p.gastos.presupuestado > 0 => "Ver presupuesto",
        Ok(_) => "Configurar presupuesto",
        Err(_) => "Ver presupuesto",
    };
    let boton_presupuesto = Button::new("resumen-ir-presupuesto")
        .debug_selector(|| "resumen-ir-presupuesto".into())
        .outline()
        .small()
        .icon(IconName::ChartPie)
        .etiqueta(etiqueta_presupuesto)
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(ir_presupuesto.clone())));
    let cuerpo = match presupuesto {
        Ok(p) => ejecucion(p, formato, cx),
        Err(error) => v_flex()
            .flex_grow(1.)
            .child(error_banner(error.to_string(), cx)),
    };

    panel("Presupuesto de gastos", mes, rems(20.), cx)
        .child(cuerpo)
        .child(h_flex().justify_end().child(boton_presupuesto))
}

fn excedidas(partidas: &[EstadoPartidaPresupuesto]) -> Option<String> {
    let nombres: Vec<_> = partidas
        .iter()
        .filter(|p| p.excedido())
        .map(|p| p.categoria.nombre.as_str())
        .collect();
    match nombres.len() {
        0 => None,
        1 => Some(format!("1 categoría excedida: {}", nombres[0])),
        n => Some(format!("{n} categorías excedidas: {}", nombres.join(", "))),
    }
}

fn ejecucion(presupuesto: &ResumenPresupuestoMensual, formato: FormatoNumero, cx: &App) -> Div {
    let tema = cx.theme();
    let gastos = &presupuesto.gastos;
    let dinero = |monto| formatear_dinero(monto, &presupuesto.moneda, formato);
    let cuerpo = v_flex().flex_grow(1.).gap_2().child(fila_metrica(
        "Gastado",
        dinero(gastos.real),
        tema.foreground,
        cx,
    ));
    let Some(pct) = gastos.porcentaje_ejecucion() else {
        return cuerpo.child(
            div()
                .text_sm()
                .text_color(tema.muted_foreground)
                .child("No hay un presupuesto de gastos para este mes y moneda."),
        );
    };
    let flujo = DireccionFlujo::Salida;
    let diferencia = gastos.diferencia(&flujo);
    let etiqueta = if diferencia < 0 { "Exceso" } else { "Restante" };
    let color = color_diferencia_presupuesto(diferencia, tema.foreground, cx);
    cuerpo
        .child(fila_metrica(
            "Presupuestado",
            dinero(gastos.presupuestado),
            tema.foreground,
            cx,
        ))
        .child(
            h_flex()
                .w_full()
                .gap_3()
                .child(div().flex_1().min_w_0().child(barra_progreso_presupuesto(
                    Some(pct),
                    gastos.estado(&flujo),
                    cx,
                )))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .child(formatear_porcentaje_decimal(pct, formato, false)),
                ),
        )
        .child(fila_metrica(
            etiqueta,
            formatear_dinero_absoluto(diferencia, &presupuesto.moneda, formato),
            color,
            cx,
        ))
        .when_some(excedidas(&presupuesto.partidas), |el, aviso| {
            el.child(
                div()
                    .id("resumen-excedidas")
                    .debug_selector(|| "resumen-excedidas".into())
                    .text_xs()
                    .text_color(tema.danger)
                    .truncate()
                    .child(aviso.clone())
                    .tooltip(move |window, cx| Tooltip::new(aviso.clone()).build(window, cx)),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::excedidas;
    use gfp_dominio::entidades::{
        Categoria, CategoriaId, DireccionFlujo, EstadoPartidaPresupuesto, PresupuestoId,
    };

    #[test]
    fn alerta_identifica_solo_los_gastos_que_superan_un_limite_asignado() {
        let partida = |id, nombre: &str, tipo, presupuestado, real| EstadoPartidaPresupuesto {
            presupuesto_id: (presupuestado > 0).then_some(PresupuestoId(id)),
            categoria: Categoria {
                id: CategoriaId(id),
                nombre: nombre.to_string(),
                tipo,
            },
            presupuestado,
            real,
        };
        let partidas = [
            partida(1, "Salario", DireccionFlujo::Entrada, 100, 150),
            partida(2, "Ocio", DireccionFlujo::Salida, 0, 10),
            partida(3, "Transporte", DireccionFlujo::Salida, 20, 20),
            partida(4, "Servicios", DireccionFlujo::Salida, 30, 31),
            partida(5, "Alimentación", DireccionFlujo::Salida, 50, 62),
        ];
        assert_eq!(excedidas(&partidas[..3]), None);
        assert_eq!(
            excedidas(&partidas[..4]).as_deref(),
            Some("1 categoría excedida: Servicios")
        );
        assert_eq!(
            excedidas(&partidas).as_deref(),
            Some("2 categorías excedidas: Servicios, Alimentación")
        );
    }
}
