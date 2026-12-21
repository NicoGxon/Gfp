use gfp_dominio::entidades::{Moneda, PeriodoMensual};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
use crate::components::form::desplegable;
use crate::format::nombre_mes;

pub fn selector_moneda<T: 'static>(
    monedas: &[Moneda],
    activa: &Moneda,
    elegir: fn(&mut T, String),
    cx: &Context<T>,
) -> Option<AnyElement> {
    if monedas.len() <= 1 {
        return None;
    }
    let opciones = monedas
        .iter()
        .map(|m| (m.codigo.clone(), m.codigo.clone()))
        .collect();
    Some(
        div()
            .w(rems(7.25))
            .max_w_full()
            .child(desplegable(
                "filtro-moneda",
                opciones,
                activa.codigo.clone(),
                elegir,
                cx,
            ))
            .into_any_element(),
    )
}

fn opciones_anio(periodo: PeriodoMensual) -> Vec<(PeriodoMensual, String)> {
    let anio = periodo.anio();
    (anio.saturating_sub(5)..=anio.saturating_add(5))
        .rev()
        .map(|a| {
            (
                PeriodoMensual::nuevo(a, periodo.mes()).unwrap(),
                a.to_string(),
            )
        })
        .collect()
}

pub fn selector_periodo<T: 'static>(
    periodo: PeriodoMensual,
    hoy: PeriodoMensual,
    elegir: fn(&mut T, PeriodoMensual),
    cx: &Context<T>,
) -> impl IntoElement + use<T> {
    let meses = (1..=12)
        .map(|mes| {
            (
                PeriodoMensual::nuevo(periodo.anio(), mes).unwrap(),
                nombre_mes(mes).to_owned(),
            )
        })
        .collect();
    let cambiar = move |nuevo| {
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            elegir(this, nuevo);
            cx.notify();
        })
    };

    h_flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(
            Button::new("mes-anterior")
                .debug_selector(|| "mes-anterior".into())
                .outline()
                .icon(IconName::ChevronLeft)
                .tooltip("Mes anterior")
                .on_click(cambiar(periodo.mes_anterior())),
        )
        .child(
            div()
                .w(rems(9.))
                .child(desplegable("filtro-mes", meses, periodo, elegir, cx)),
        )
        .child(div().w(rems(6.)).child(desplegable(
            "filtro-anio",
            opciones_anio(periodo),
            periodo,
            elegir,
            cx,
        )))
        .child(
            Button::new("mes-siguiente")
                .outline()
                .icon(IconName::ChevronRight)
                .tooltip("Mes siguiente")
                .on_click(cambiar(periodo.mes_siguiente())),
        )
        .when(periodo != hoy, |el| {
            el.child(
                Button::new("mes-actual")
                    .debug_selector(|| "mes-actual".into())
                    .ghost()
                    .small()
                    .etiqueta("Hoy")
                    .tooltip("Volver al mes actual")
                    .on_click(cambiar(hoy)),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::{PeriodoMensual, opciones_anio};

    #[test]
    fn selector_de_anio_conserva_mes_y_permite_desplazarse_fuera_del_rango_inicial() {
        let periodo = PeriodoMensual::nuevo(2026, 12).unwrap();
        let opciones = opciones_anio(periodo);
        assert_eq!(opciones[5].0, periodo);
        assert!(opciones.iter().all(|(p, _)| p.mes() == 12));
        assert_eq!(opciones_anio(opciones[0].0)[0].0.anio(), 2036);
    }
}
