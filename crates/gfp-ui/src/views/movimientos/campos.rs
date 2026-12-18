use chrono::NaiveDate;
use gfp_config::FormatoConfig;
use gfp_dominio::entidades::Moneda;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::{fecha::CampoFecha, form::form_field, money_input::campo_monto};
use crate::format::parsear_monto;

/// Los dos formularios comparten la entrada y validación de fecha e importe.
pub(super) struct CamposOperacion {
    fecha: Entity<CampoFecha>,
    monto: Entity<InputState>,
    formato: FormatoConfig,
    error_fecha: Option<String>,
    error_monto: Option<String>,
}

impl CamposOperacion {
    pub fn new<T: 'static>(
        fecha: NaiveDate,
        monto: String,
        formato: FormatoConfig,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        Self {
            fecha: cx.new(|cx| CampoFecha::new(fecha, formato.formato_fecha, window, cx)),
            monto: campo_monto(monto, formato.formato_numero, window, cx),
            formato,
            error_fecha: None,
            error_monto: None,
        }
    }

    pub fn validar(&mut self, moneda: &Moneda, cx: &App) -> Result<(NaiveDate, i64), String> {
        let fecha = self.fecha.read(cx).valor(cx);
        let monto = parsear_monto(
            &self.monto.read(cx).value(),
            moneda.decimales,
            false,
            self.formato.formato_numero,
        )
        .and_then(|m| {
            if m > 0 {
                Ok(m)
            } else {
                Err("debe ser mayor que cero")
            }
        })
        .map_err(|msg| format!("Monto inválido: {msg}."));
        self.error_fecha = fecha.as_ref().err().cloned();
        self.error_monto = monto.as_ref().err().cloned();
        Ok((fecha?, monto?))
    }

    pub fn tiene_errores(&self) -> bool {
        self.error_fecha.is_some() || self.error_monto.is_some()
    }

    pub fn establecer_monto(&mut self, valor: String, window: &mut Window, cx: &mut App) {
        self.monto.update(cx, |estado, cx| {
            estado.replace_all(valor, window, cx);
        });
        self.error_monto = None;
    }

    pub fn fila(&self, etiqueta_monto: String, cx: &App) -> impl IntoElement {
        let columna = |control: AnyElement, error: Option<String>| {
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(control)
                .when_some(error, |el, mensaje| {
                    el.child(div().text_sm().text_color(cx.theme().danger).child(mensaje))
                })
        };
        let fecha = form_field(
            format!("Fecha ({})", self.formato.formato_fecha.etiqueta()),
            self.fecha.clone(),
            cx,
        );
        let monto = form_field(etiqueta_monto, Input::new(&self.monto).text_right(), cx);
        h_flex()
            .items_start()
            .gap_3()
            .child(columna(fecha.into_any_element(), self.error_fecha.clone()))
            .child(columna(monto.into_any_element(), self.error_monto.clone()))
    }
}
