use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::form::desplegable;

use super::MovimientosView;

pub(super) fn render(vista: &MovimientosView, cx: &Context<MovimientosView>) -> impl IntoElement {
    let opciones = std::iter::once((None, "Todas las cuentas".into()))
        .chain(
            vista
                .store
                .read(cx)
                .cuentas()
                .iter()
                .filter(|c| {
                    vista
                        .filtro_mes
                        .as_ref()
                        .is_none_or(|f| c.moneda.codigo == f.mes.codigo_moneda)
                })
                .map(|c| (Some(c.id), format!("{} ({})", c.nombre, c.moneda.codigo))),
        )
        .collect();
    let cuentas = div().w(rems(16.25)).max_w_full().child(desplegable(
        "filtro-cuenta",
        opciones,
        vista.filtro_cuenta,
        |this: &mut MovimientosView, id| this.filtro_cuenta = id,
        cx,
    ));
    h_flex().flex_wrap().gap_3().child(cuentas).when_some(
        vista.filtro_mes.as_ref(),
        |el, filtro| {
            let etiqueta = if filtro.solo_pendientes {
                format!("Pendientes · {}", filtro.mes.etiqueta())
            } else {
                filtro.mes.etiqueta()
            };
            el.child(div().text_sm().child(etiqueta)).child(
                Button::new("mov-quitar-filtro-mes")
                    .debug_selector(|| "mov-quitar-filtro-mes".into())
                    .outline()
                    .label("Quitar filtro")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filtro_mes = None;
                        cx.notify();
                    })),
            )
        },
    )
}
