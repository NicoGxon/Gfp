use gfp_dominio::entidades::Movimiento;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{FiltroMensual, FiltroMovimientos, ResumenEvent, ResumenView};
use crate::components::EmptyState;
use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::format::formatear_dinero;
use crate::store::AppStore;

const LIMITE: usize = 5;

pub(super) fn render(store: &AppStore, mes: FiltroMensual, cx: &Context<ResumenView>) -> Div {
    let tema = cx.theme();
    let subtitulo = mes.etiqueta();
    let filtro = FiltroMovimientos {
        mes,
        solo_pendientes: false,
    };
    let filas: Vec<_> = store
        .movimientos()
        .iter()
        .rev()
        .filter(|m| filtro.contiene(m))
        .take(LIMITE)
        .enumerate()
        .map(|(i, m)| fila(store, m, i, cx))
        .collect();
    let cabecera = h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .gap_2()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .child("Últimos movimientos"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(tema.muted_foreground)
                        .child(subtitulo),
                ),
        )
        .when(!filas.is_empty(), |el| {
            el.child(
                Button::new("resumen-ver-todos")
                    .debug_selector(|| "resumen-ver-todos".into())
                    .outline()
                    .small()
                    .label("Ver todos")
                    .icon(IconName::ChevronRight)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ResumenEvent::IrAMovimientos(filtro.clone()));
                    })),
            )
        });
    let seccion = v_flex().w_full().min_w_0().gap_3().child(cabecera);
    if filas.is_empty() {
        return seccion.child(EmptyState::new(
            "No hay movimientos para este mes y moneda.",
        ));
    }
    seccion.child(
        v_flex()
            .rounded(tema.radius_lg)
            .border_1()
            .border_color(tema.border)
            .children(filas),
    )
}

fn fila(store: &AppStore, m: &Movimiento, indice: usize, cx: &App) -> Div {
    let tema = cx.theme();
    let descripcion = if m.descripcion.is_empty() {
        "(Sin descripción)".to_owned()
    } else {
        m.descripcion.clone()
    };
    let detalle = format!(
        "{} · {} · {}",
        m.fecha.format(store.formato_fecha().patron()),
        store.nombre_cuenta(m.cuenta_id),
        store.categoria_movimiento(m)
    );
    let importe = formatear_dinero(m.monto.monto, &m.monto.moneda, store.formato_numero());
    let id = m.id;
    h_flex()
        .debug_selector(move || format!("reciente-{id}"))
        .w_full()
        .min_w_0()
        .flex_wrap()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .when(indice > 0, |el| el.border_t_1().border_color(tema.border))
        .child(
            v_flex()
                .min_w_0()
                .flex_grow(1.)
                .flex_basis(rems(14.))
                .gap_1()
                .child(div().text_sm().font_medium().truncate().child(descripcion))
                .child(
                    div()
                        .text_xs()
                        .text_color(tema.muted_foreground)
                        .truncate()
                        .child(detalle),
                ),
        )
        .child(
            h_flex()
                .min_w_0()
                .flex_wrap()
                .gap_2()
                .child(tag_clasificacion(&m.transaccion))
                .child(tag_estado(&m.estado))
                .child(
                    div()
                        .min_w(rems(10.5))
                        .text_right()
                        .text_sm()
                        .font_semibold()
                        .font_family(tema.mono_font_family.clone())
                        .child(importe),
                ),
        )
}
