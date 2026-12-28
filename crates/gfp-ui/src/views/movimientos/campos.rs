use chrono::NaiveDate;
use gfp_config::{FormatoConfig, FormatoNumero};
use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::InputOpticoExt;
use crate::components::fecha::CampoFecha;
use crate::components::form::{desplegable_opcional, form_field};
use crate::components::money_input::campo_monto;
use crate::format::{formatear_dinero, parsear_monto};

/// Los formularios de movimientos, transferencias e inversiones comparten
/// la entrada y validación de fecha e importe.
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

    pub fn limpiar_errores(&mut self) {
        self.error_fecha = None;
        self.error_monto = None;
    }

    pub fn establecer_monto(&mut self, valor: String, window: &mut Window, cx: &mut App) {
        self.monto.update(cx, |estado, cx| {
            estado.replace_all(valor, window, cx);
        });
        self.error_monto = None;
    }

    pub fn fila_para_moneda(
        &self,
        moneda: Option<&Moneda>,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement {
        let etiqueta_monto = match moneda {
            Some(m) => format!("Monto ({})", m.codigo),
            None => "Monto".to_string(),
        };
        self.fila(etiqueta_monto, window, cx)
    }

    fn fila(&self, etiqueta_monto: String, window: &Window, cx: &App) -> impl IntoElement {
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
        let monto = form_field(
            etiqueta_monto,
            Input::new(&self.monto)
                .text_right()
                .centrado_optico(window, cx),
            cx,
        );
        h_flex()
            .items_start()
            .gap_3()
            .child(columna(fecha.into_any_element(), self.error_fecha.clone()))
            .child(columna(monto.into_any_element(), self.error_monto.clone()))
    }
}

pub(super) fn buscar_cuenta(cuentas: &[Cuenta], id: Option<CuentaId>) -> Option<&Cuenta> {
    let id = id?;
    cuentas.iter().find(|c| c.id == id)
}

pub(super) fn opciones_cuentas<'a>(
    cuentas: impl IntoIterator<Item = &'a Cuenta>,
) -> Vec<(CuentaId, String)> {
    cuentas
        .into_iter()
        .map(|c| (c.id, etiqueta_cuenta(c)))
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn campo_cuenta_con_saldo<T: 'static>(
    id: &'static str,
    etiqueta: &'static str,
    placeholder: &'static str,
    opciones: Vec<(CuentaId, String)>,
    actual: Option<&Cuenta>,
    formato: FormatoNumero,
    elegir: fn(&mut T, CuentaId),
    cx: &Context<T>,
) -> AnyElement {
    v_flex()
        .gap_1()
        .child(form_field(
            etiqueta,
            desplegable_opcional(
                id,
                placeholder,
                opciones,
                actual.map(|c| c.id),
                elegir,
                cx,
            ),
            cx,
        ))
        .when_some(actual, |el, c| el.child(texto_saldo_cuenta(c, formato, cx)))
        .into_any_element()
}

fn etiqueta_cuenta(cuenta: &Cuenta) -> String {
    format!("{} ({})", cuenta.nombre, cuenta.moneda.codigo)
}

fn texto_saldo_cuenta(cuenta: &Cuenta, formato: FormatoNumero, cx: &App) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(format!(
            "Saldo: {}",
            formatear_dinero(cuenta.saldo, &cuenta.moneda, formato)
        ))
}
