use super::campos::CamposOperacion;
use chrono::Local;
use gfp_dominio::entidades::Cuenta;
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario};
use crate::components::form::{desplegable, error_banner, fila_campos, form_field};
use crate::format::formatear_dinero;
use crate::store::AppStore;

pub struct TransferenciaForm {
    store: Entity<AppStore>,
    cuentas: Vec<Cuenta>,
    origen_idx: usize,
    destino_idx: usize,
    operacion: CamposOperacion,
    descripcion_input: Entity<InputState>,
    error: Option<String>,
}

impl TransferenciaForm {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cuentas = store.read(cx).cuentas().to_vec();
        let destino_idx = cuentas
            .first()
            .and_then(|origen| {
                cuentas
                    .iter()
                    .position(|c| c.id != origen.id && c.moneda == origen.moneda)
            })
            .unwrap_or(usize::from(cuentas.len() > 1));
        let operacion = CamposOperacion::new(
            Local::now().date_naive(),
            String::new(),
            store.read(cx).configuracion().formato.clone(),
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
            operacion,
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
        let opciones = self
            .cuentas
            .iter()
            .enumerate()
            .map(|(idx, cuenta)| (idx, format!("{} ({})", cuenta.nombre, cuenta.moneda.codigo)))
            .collect();
        desplegable(
            id_prefix,
            opciones,
            seleccionada,
            if es_origen {
                |this: &mut Self, idx| this.origen_idx = idx
            } else {
                |this: &mut Self, idx| this.destino_idx = idx
            },
            cx,
        )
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

        let (fecha, monto) = self.operacion.validar(&origen.moneda, cx)?;
        if origen.id == destino.id {
            return Err("Elige una cuenta de destino distinta de la de origen.".into());
        }
        if origen.moneda.codigo != destino.moneda.codigo {
            return Err("Las cuentas deben tener la misma moneda.".into());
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
        self.error = error.filter(|_| !self.operacion.tiene_errores());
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
                    "Saldo: {}",
                    formatear_dinero(cuenta.saldo, &cuenta.moneda, formato)
                ))
        };
        let etiqueta_monto = match self.cuentas.get(self.origen_idx) {
            Some(c) => format!("Monto ({})", c.moneda.codigo),
            None => "Monto".to_string(),
        };

        v_flex()
            .gap_3()
            .child(fila_campos(
                v_flex()
                    .gap_1()
                    .child(form_field(
                        "Cuenta de origen",
                        self.render_selector_cuentas("trf-origen", self.origen_idx, true, cx),
                        cx,
                    ))
                    .child(saldo(&self.cuentas[self.origen_idx])),
                v_flex()
                    .gap_1()
                    .child(form_field(
                        "Cuenta de destino",
                        self.render_selector_cuentas("trf-destino", self.destino_idx, false, cx),
                        cx,
                    ))
                    .child(saldo(&self.cuentas[self.destino_idx])),
            ))
            .child(self.operacion.fila(etiqueta_monto, cx))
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
        ANCHO_FORMULARIO,
        "Transferir",
        form,
        window,
        cx,
    );
}
