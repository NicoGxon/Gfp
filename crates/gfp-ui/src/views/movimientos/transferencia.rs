use chrono::Local;
use gfp_dominio::entidades::{Cuenta, NaiveDate};
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{FormularioDialog, abrir_dialog_formulario};
use crate::components::form::{error_banner, form_field, toggle_button};
use crate::format::{formatear_dinero, parsear_monto};
use crate::store::AppStore;

pub struct TransferenciaForm {
    store: Entity<AppStore>,
    cuentas: Vec<Cuenta>,
    origen_idx: usize,
    destino_idx: usize,
    fecha_input: Entity<InputState>,
    monto_input: Entity<InputState>,
    descripcion_input: Entity<InputState>,
    error: Option<String>,
}

impl TransferenciaForm {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cuentas = store.read(cx).cuentas().to_vec();
        let destino_idx = if cuentas.len() > 1 { 1 } else { 0 };
        let hoy = Local::now().date_naive().format("%Y-%m-%d").to_string();

        let fecha_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("YYYY-MM-DD")
                .default_value(hoy)
        });

        let monto_input = crate::components::money_input::campo_monto(
            String::new(),
            store.read(cx).formato_numero(),
            window,
            cx,
        );

        let descripcion_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Ej. Ahorro mensual, Pago tarjeta...")
        });

        Self {
            store,
            cuentas,
            origen_idx: 0,
            destino_idx,
            fecha_input,
            monto_input,
            descripcion_input,
            error: None,
        }
    }

    fn render_selector_cuentas(
        &self,
        id_prefix: &'static str,
        seleccionada: usize,
        es_origen: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(self.cuentas.iter().enumerate().map(|(idx, cuenta)| {
                toggle_button(
                    (id_prefix, idx),
                    format!("{} ({})", cuenta.nombre, cuenta.moneda.codigo),
                    None,
                    idx == seleccionada,
                    cx.listener(move |this, _, _, cx| {
                        if es_origen {
                            this.origen_idx = idx;
                        } else {
                            this.destino_idx = idx;
                        }
                        cx.notify();
                    }),
                )
            }))
            .into_any_element()
    }
}

impl FormularioDialog for TransferenciaForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let (Some(origen), Some(destino)) = (
            self.cuentas.get(self.origen_idx).cloned(),
            self.cuentas.get(self.destino_idx).cloned(),
        ) else {
            return Err("Necesitas al menos 2 cuentas registradas.".to_string());
        };

        let fecha_str = self.fecha_input.read(cx).value().trim().to_string();
        let fecha = NaiveDate::parse_from_str(&fecha_str, "%Y-%m-%d")
            .map_err(|_| "Fecha inválida. Usa el formato YYYY-MM-DD.".to_string())?;

        let monto_str = self.monto_input.read(cx).value();
        let monto = parsear_monto(
            &monto_str,
            origen.moneda.decimales,
            false,
            self.store.read(cx).formato_numero(),
        )
        .map_err(|msg| format!("Monto inválido: {}", msg))?;
        if monto <= 0 {
            return Err("El monto a transferir debe ser mayor que cero.".to_string());
        }

        let descripcion = self.descripcion_input.read(cx).value().trim().to_string();

        let solicitud = SolicitudTransferencia {
            origen_id: origen.id,
            destino_id: destino.id,
            fecha,
            monto,
            descripcion,
        };

        self.store
            .update(cx, |s, cx| s.transferir(solicitud, cx))
            .map(|(salida, _)| {
                format!(
                    "Transferencia realizada ({}).",
                    formatear_dinero(
                        salida.monto.monto,
                        &salida.monto.moneda,
                        self.store.read(cx).formato_numero()
                    )
                )
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for TransferenciaForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.cuentas.len() < 2 {
            return v_flex()
                .py_2()
                .child(error_banner(
                    "Registra dos cuentas de la misma moneda para poder transferir.",
                    cx,
                ))
                .into_any_element();
        }
        let formato = self.store.read(cx).formato_numero();
        let saldo = |cuenta: &Cuenta| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "Saldo actual: {}",
                    formatear_dinero(cuenta.saldo, &cuenta.moneda, formato)
                ))
        };
        let etiqueta_monto = match self.cuentas.get(self.origen_idx) {
            Some(c) => format!("Monto ({})", c.moneda.codigo),
            None => "Monto".to_string(),
        };

        v_flex()
            .gap_4()
            .py_2()
            .child(form_field(
                "Cuenta de origen",
                self.render_selector_cuentas("trf-origen", self.origen_idx, true, cx),
                cx,
            ))
            .child(saldo(&self.cuentas[self.origen_idx]))
            .child(form_field(
                "Cuenta de destino",
                self.render_selector_cuentas("trf-destino", self.destino_idx, false, cx),
                cx,
            ))
            .child(saldo(&self.cuentas[self.destino_idx]))
            .child(
                h_flex()
                    .gap_3()
                    .child(div().flex_1().child(form_field(
                        "Fecha (YYYY-MM-DD)",
                        Input::new(&self.fecha_input),
                        cx,
                    )))
                    .child(div().flex_1().child(form_field(
                        etiqueta_monto,
                        Input::new(&self.monto_input).text_right(),
                        cx,
                    ))),
            )
            .child(form_field(
                "Descripción",
                Input::new(&self.descripcion_input),
                cx,
            ))
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
            .into_any_element()
    }
}

pub fn abrir_dialog_transferencia(store: Entity<AppStore>, window: &mut Window, cx: &mut App) {
    let form = cx.new(|cx| TransferenciaForm::new(store, window, cx));
    abrir_dialog_formulario(
        "Transferir entre cuentas",
        px(520.),
        "Transferir",
        form,
        window,
        cx,
    );
}
