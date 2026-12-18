use super::campos::CamposOperacion;
use chrono::Local;
use gfp_dominio::entidades::{Cuenta, Movimiento, MovimientoId, ProgresoDeuda, TipoCuenta};
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario};
use crate::components::form::{desplegable, error_banner, fila_campos, form_field};
use crate::format::{formatear_dinero, formatear_monto_editable};
use crate::store::AppStore;

pub struct TransferenciaForm {
    store: Entity<AppStore>,
    cuentas: Vec<Cuenta>,
    origen_idx: usize,
    destino_idx: usize,
    deuda_id: Option<MovimientoId>,
    pendiente_prellenar: Option<MovimientoId>,
    operacion: CamposOperacion,
    descripcion_input: Entity<InputState>,
    error: Option<String>,
}

impl TransferenciaForm {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_con_deuda(store, None, window, cx)
    }

    pub fn new_con_deuda(
        store: Entity<AppStore>,
        deuda_inicial: Option<&Movimiento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (cuentas, formato_cfg, monto_inicial, desc_inicial, origen_idx, destino_idx, deuda_id) = {
            let s = store.read(cx);
            let cuentas = s.cuentas().to_vec();
            let formato_cfg = s.configuracion().formato.clone();

            if let Some(deuda) = deuda_inicial {
                let destino_idx = cuentas
                    .iter()
                    .position(|c| c.id == deuda.cuenta_id)
                    .unwrap_or(0);
                // Preferir una cuenta líquida (Banco/Efectivo) de la misma moneda como origen.
                let origen_idx = cuentas
                    .iter()
                    .position(|c| {
                        c.id != deuda.cuenta_id
                            && c.moneda == deuda.monto.moneda
                            && c.tipo != TipoCuenta::TarjetaCredito
                    })
                    .or_else(|| {
                        cuentas
                            .iter()
                            .position(|c| c.id != deuda.cuenta_id && c.moneda == deuda.monto.moneda)
                    })
                    .unwrap_or(0);
                let progreso = s.progreso_deuda(deuda);
                let monto_str = progreso
                    .map(|p| {
                        formatear_monto_editable(
                            p.monto_cuota_sugerido(),
                            deuda.monto.moneda.decimales,
                            formato_cfg.formato_numero,
                        )
                    })
                    .unwrap_or_default();
                let desc_str = sugerir_descripcion_pago(deuda, progreso);
                (
                    cuentas,
                    formato_cfg,
                    monto_str,
                    desc_str,
                    origen_idx,
                    destino_idx,
                    Some(deuda.id),
                )
            } else {
                let destino_idx = cuentas
                    .first()
                    .and_then(|origen| {
                        cuentas
                            .iter()
                            .position(|c| c.id != origen.id && c.moneda == origen.moneda)
                    })
                    .unwrap_or(usize::from(cuentas.len() > 1));
                (
                    cuentas,
                    formato_cfg,
                    String::new(),
                    String::new(),
                    0,
                    destino_idx,
                    None,
                )
            }
        };

        let operacion = CamposOperacion::new(
            Local::now().date_naive(),
            monto_inicial,
            formato_cfg,
            window,
            cx,
        );

        let descripcion_input = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx).placeholder("Ej. Ahorro mensual, Pago tarjeta...");
            if !desc_inicial.is_empty() {
                state = state.default_value(desc_inicial);
            }
            state
        });

        Self {
            store,
            cuentas,
            origen_idx,
            destino_idx,
            deuda_id,
            pendiente_prellenar: None,
            operacion,
            descripcion_input,
            error: None,
        }
    }

    fn aplicar_prellenado_deuda(&mut self, deuda_id: MovimientoId, window: &mut Window, cx: &mut Context<Self>) {
        let datos = {
            let s = self.store.read(cx);
            s.movimiento(deuda_id).and_then(|deuda| {
                let progreso = s.progreso_deuda(deuda)?;
                let monto_str = formatear_monto_editable(
                    progreso.monto_cuota_sugerido(),
                    deuda.monto.moneda.decimales,
                    s.formato_numero(),
                );
                let desc_str = sugerir_descripcion_pago(deuda, Some(progreso));
                Some((monto_str, desc_str))
            })
        };
        if let Some((monto_str, desc_str)) = datos {
            if !monto_str.is_empty() {
                self.operacion.establecer_monto(monto_str, window, cx);
            }
            if !desc_str.is_empty() {
                self.descripcion_input.update(cx, |estado, cx| {
                    estado.replace_all(desc_str, window, cx);
                });
            }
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
                |this: &mut Self, idx| {
                    if this.destino_idx != idx {
                        this.destino_idx = idx;
                        this.deuda_id = None;
                        this.pendiente_prellenar = None;
                    }
                }
            },
            cx,
        )
        .into_any_element()
    }

    fn render_selector_deuda(&self, destino: &Cuenta, cx: &Context<Self>) -> Option<AnyElement> {
        if destino.tipo != TipoCuenta::TarjetaCredito {
            return None;
        }
        let store = self.store.read(cx);
        let formato = store.formato_numero();
        let deudas = store.deudas_pendientes_tarjeta(destino.id);
        if deudas.is_empty() {
            return None;
        }

        let seleccion_valida = self
            .deuda_id
            .filter(|id| deudas.iter().any(|(d, _)| d.id == *id));

        let opciones: Vec<(Option<MovimientoId>, String)> =
            std::iter::once((None, "Sin vincular (abono general a la tarjeta)".to_string()))
                .chain(deudas.iter().map(|(deuda, progreso)| {
                    let nombre = if deuda.descripcion.is_empty() {
                        format!("Deuda #{}", deuda.id)
                    } else {
                        deuda.descripcion.clone()
                    };
                    let avance = match progreso.cuotas_totales {
                        Some(total) => format!("{}/{} cuotas", progreso.cuotas_pagadas, total),
                        None => format!(
                            "{} {}",
                            progreso.cuotas_pagadas,
                            if progreso.cuotas_pagadas == 1 {
                                "pago"
                            } else {
                                "pagos"
                            }
                        ),
                    };
                    let restante =
                        formatear_dinero(progreso.saldo_pendiente, &deuda.monto.moneda, formato);
                    (
                        Some(deuda.id),
                        format!("{nombre} · {avance} · Restan {restante}"),
                    )
                }))
                .collect();

        let detalle_seleccion = seleccion_valida.and_then(|id| {
            deudas
                .iter()
                .find(|(d, _)| d.id == id)
                .map(|(deuda, progreso)| {
                    let restante =
                        formatear_dinero(progreso.saldo_pendiente, &deuda.monto.moneda, formato);
                    let cuotas_txt = match progreso.cuotas_totales {
                        Some(total) => format!("Cuotas: {}/{} · ", progreso.cuotas_pagadas, total),
                        None => String::new(),
                    };
                    format!(
                        "{cuotas_txt}Restante: {restante} · Puedes abonar más para adelantar saldo."
                    )
                })
        });

        Some(
            v_flex()
                .gap_1()
                .child(form_field(
                    "Vincular a deuda pendiente (opcional)",
                    desplegable(
                        "trf-deuda",
                        opciones,
                        seleccion_valida,
                        |this: &mut Self, id| {
                            if this.deuda_id != id {
                                this.deuda_id = id;
                                this.pendiente_prellenar = id;
                            }
                        },
                        cx,
                    ),
                    cx,
                ))
                .when_some(detalle_seleccion, |el, texto| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(texto),
                    )
                })
                .into_any_element(),
        )
    }
}

fn sugerir_descripcion_pago(deuda: &Movimiento, progreso: Option<ProgresoDeuda>) -> String {
    let base = if deuda.descripcion.is_empty() {
        format!("deuda #{}", deuda.id)
    } else {
        deuda.descripcion.clone()
    };
    match progreso.and_then(|p| p.cuotas_totales.map(|total| (p.cuotas_pagadas + 1, total))) {
        Some((siguiente, total)) => format!("Cuota {siguiente}/{total} · {base}"),
        None => format!("Pago · {base}"),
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
        let deuda_id = if destino.tipo == TipoCuenta::TarjetaCredito {
            self.deuda_id
        } else {
            None
        };

        let solicitud = SolicitudTransferencia {
            origen_id: origen.id,
            destino_id: destino.id,
            fecha,
            monto,
            descripcion,
            deuda_id,
        };

        self.store
            .update(cx, |s, cx| s.transferir(solicitud, cx))
            .map(|(salida, _)| {
                let monto_fmt = formatear_dinero(
                    salida.monto.monto,
                    &salida.monto.moneda,
                    self.store.read(cx).formato_numero(),
                );
                if let Some(id) = deuda_id {
                    format!("Pago registrado y vinculado a la deuda #{id} ({monto_fmt}).")
                } else {
                    format!("Transferencia realizada ({monto_fmt}).")
                }
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error.filter(|_| !self.operacion.tiene_errores());
        cx.notify();
    }
}

impl Render for TransferenciaForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(deuda_id) = self.pendiente_prellenar.take() {
            self.aplicar_prellenado_deuda(deuda_id, window, cx);
        }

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
        let selector_deuda = self
            .cuentas
            .get(self.destino_idx)
            .and_then(|destino| self.render_selector_deuda(destino, cx));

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
            .when_some(selector_deuda, |el, selector| el.child(selector))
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

pub fn abrir_dialog_pago_deuda(
    store: Entity<AppStore>,
    deuda: Movimiento,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| TransferenciaForm::new_con_deuda(store, Some(&deuda), window, cx));
    abrir_dialog_formulario(
        "Registrar pago de deuda",
        ANCHO_FORMULARIO,
        "Registrar pago",
        form,
        window,
        cx,
    );
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_config::{Configuracion, DirectorioApp};
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gpui_kit::component::Root;
    use gpui_kit::{AppContext, Modifiers, TestAppContext, px, size};

    use super::abrir_dialog_pago_deuda;
    use crate::store::AppStore;

    #[gpui_kit::test]
    fn confirmar_pago_deuda_funciona_al_primer_clic_sin_enfocar_campos(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let store = AppStore::abrir(dir, Configuracion::default(), ":memory:").unwrap();
        let store = cx.new(|_| store);

        let (banco_id, visa_id, deuda) = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let banco = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Banco".into(),
                        tipo: TipoCuenta::Banco,
                        moneda: cop.clone(),
                        saldo: 1_000_000,
                    },
                    cx,
                )
                .unwrap();
            let visa = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Visa".into(),
                        tipo: TipoCuenta::TarjetaCredito,
                        moneda: cop.clone(),
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            let deuda = s
                .registrar_movimiento(
                    SolicitudMovimiento {
                        cuenta_id: visa.id,
                        categoria_id: None,
                        fecha: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
                        monto: Dinero {
                            monto: 300_000,
                            moneda: cop,
                        },
                        transaccion: ClasificacionTransaccion::Gasto,
                        tipo: DireccionFlujo::Salida,
                        descripcion: "Compra 3 cuotas".into(),
                        estado: EstadoTransaccion::Pendiente,
                        cuotas_totales: Some(3),
                    },
                    cx,
                )
                .unwrap();
            (banco.id, visa.id, deuda)
        });

        cx.update(gpui_kit::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        cx.simulate_resize(size(px(1000.), px(800.)));

        let store_dialog = store.clone();
        let deuda_dialog = deuda.clone();
        cx.update(|window, cx| {
            abrir_dialog_pago_deuda(store_dialog, deuda_dialog, window, cx);
            window.refresh();
            window.draw(cx).clear(cx);
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });

        // Sin hacer clic en ningún input (monto o descripción), pulsar el botón principal directamente.
        let boton = cx
            .debug_bounds("dialog-form-guardar")
            .expect("Debe renderizar el botón de confirmación del diálogo");
        cx.simulate_click(boton.center(), Modifiers::default());
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });

        store.read_with(cx, |s, _| {
            // Cuota sugerida: 300_000 / 3 = 100_000
            assert_eq!(s.cuenta(banco_id).unwrap().saldo, 900_000);
            assert_eq!(s.cuenta(visa_id).unwrap().saldo, -200_000);
            let prog = s.progreso_deuda(s.movimiento(deuda.id).unwrap()).unwrap();
            assert_eq!(prog.cuotas_pagadas, 1);
            assert_eq!(prog.monto_pagado, 100_000);
            assert_eq!(prog.saldo_pendiente, 200_000);
        });
    }
}
