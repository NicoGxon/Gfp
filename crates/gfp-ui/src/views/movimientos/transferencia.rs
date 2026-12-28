use super::campos::{CamposOperacion, etiqueta_cuenta, texto_saldo_cuenta};
use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{Cuenta, CuentaId, Movimiento, MovimientoId, ProgresoDeuda, TipoCuenta};
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    ALTO_FORMULARIO, ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario,
};
use crate::components::form::{
    desplegable, desplegable_opcional, error_banner, fila_campos, form_field,
};
use crate::format::{
    etiqueta_conteo_pagos, fecha_actual, formatear_dinero, formatear_monto_editable,
    sugerir_descripcion_pago,
};
use crate::store::AppStore;

pub struct TransferenciaForm {
    store: Entity<AppStore>,
    cuentas: Vec<Cuenta>,
    origen_id: Option<CuentaId>,
    destino_id: Option<CuentaId>,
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
        let (cuentas, formato_cfg, monto_inicial, desc_inicial, destino_id, deuda_id) = {
            let s = store.read(cx);
            let cuentas = cuentas_transferibles(s.cuentas());
            let formato_cfg = s.configuracion().formato.clone();

            if let Some(deuda) = deuda_inicial {
                let destino_id = cuentas
                    .iter()
                    .find(|c| c.id == deuda.cuenta_id)
                    .map(|c| c.id);
                let progreso = s.progreso_deuda(deuda);
                let (monto_str, desc_str) =
                    sugerencia_pago_deuda(deuda, progreso, formato_cfg.formato_numero);
                (
                    cuentas,
                    formato_cfg,
                    monto_str,
                    desc_str,
                    destino_id,
                    Some(deuda.id),
                )
            } else {
                (
                    cuentas,
                    formato_cfg,
                    String::new(),
                    String::new(),
                    None,
                    None,
                )
            }
        };

        let operacion = CamposOperacion::new(fecha_actual(), monto_inicial, formato_cfg, window, cx);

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
            origen_id: None,
            destino_id,
            deuda_id,
            pendiente_prellenar: None,
            operacion,
            descripcion_input,
            error: None,
        }
    }

    fn cuenta_origen(&self) -> Option<&Cuenta> {
        let id = self.origen_id?;
        self.cuentas.iter().find(|c| c.id == id)
    }

    fn cuenta_destino(&self) -> Option<&Cuenta> {
        let id = self.destino_id?;
        self.cuentas.iter().find(|c| c.id == id)
    }

    fn aplicar_prellenado_deuda(
        &mut self,
        deuda_id: MovimientoId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let datos = {
            let s = self.store.read(cx);
            s.movimiento(deuda_id).and_then(|deuda| {
                let progreso = s.progreso_deuda(deuda)?;
                Some(sugerencia_pago_deuda(
                    deuda,
                    Some(progreso),
                    s.formato_numero(),
                ))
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
        seleccionada: Option<CuentaId>,
        es_origen: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let opciones = self
            .cuentas
            .iter()
            .map(|cuenta| (cuenta.id, etiqueta_cuenta(cuenta)))
            .collect();
        let placeholder = if es_origen {
            "Seleccionar origen…"
        } else {
            "Seleccionar destino…"
        };
        desplegable_opcional(
            id_prefix,
            placeholder,
            opciones,
            seleccionada,
            if es_origen {
                |this: &mut Self, id| {
                    this.origen_id = Some(id);
                    this.error = None;
                }
            } else {
                |this: &mut Self, id| {
                    if this.destino_id != Some(id) {
                        this.destino_id = Some(id);
                        this.deuda_id = None;
                        this.pendiente_prellenar = None;
                    }
                    this.error = None;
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

        let opciones: Vec<(Option<MovimientoId>, String)> = std::iter::once((
            None,
            "Sin vincular (abono general a la tarjeta)".to_string(),
        ))
        .chain(deudas.iter().map(|(deuda, progreso)| {
            (
                Some(deuda.id),
                formatear_opcion_deuda(deuda, progreso, formato),
            )
        }))
        .collect();

        let detalle_seleccion = seleccion_valida.and_then(|id| {
            deudas
                .iter()
                .find(|(d, _)| d.id == id)
                .map(|(deuda, progreso)| formatear_ayuda_deuda(deuda, progreso, formato))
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

fn cuentas_transferibles(cuentas: &[Cuenta]) -> Vec<Cuenta> {
    cuentas
        .iter()
        .filter(|c| c.tipo.es_operativa())
        .cloned()
        .collect()
}

fn sugerencia_pago_deuda(
    deuda: &Movimiento,
    progreso: Option<ProgresoDeuda>,
    formato: FormatoNumero,
) -> (String, String) {
    let monto_str = progreso
        .map(|p| {
            formatear_monto_editable(
                p.monto_cuota_sugerido(),
                deuda.monto.moneda.decimales,
                formato,
            )
        })
        .unwrap_or_default();
    let desc_str = sugerir_descripcion_pago(deuda, progreso);
    (monto_str, desc_str)
}

fn formatear_opcion_deuda(
    deuda: &Movimiento,
    progreso: &ProgresoDeuda,
    formato: FormatoNumero,
) -> String {
    let nombre = if deuda.descripcion.is_empty() {
        format!("Deuda #{}", deuda.id)
    } else {
        deuda.descripcion.clone()
    };
    let avance = match progreso.cuotas_totales {
        Some(total) => format!("{}/{} cuotas", progreso.cuotas_pagadas, total),
        None => etiqueta_conteo_pagos(progreso.cuotas_pagadas),
    };
    let restante = formatear_dinero(progreso.saldo_pendiente, &deuda.monto.moneda, formato);
    format!("{nombre} · {avance} · Restan {restante}")
}

fn formatear_ayuda_deuda(
    deuda: &Movimiento,
    progreso: &ProgresoDeuda,
    formato: FormatoNumero,
) -> String {
    let restante = formatear_dinero(progreso.saldo_pendiente, &deuda.monto.moneda, formato);
    let cuotas_txt = match progreso.cuotas_totales {
        Some(total) => format!("Cuotas: {}/{} · ", progreso.cuotas_pagadas, total),
        None => String::new(),
    };
    format!("{cuotas_txt}Restante: {restante} · Puedes abonar más para adelantar saldo.")
}

impl FormularioDialog for TransferenciaForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        if self.cuentas.len() < 2 {
            self.operacion.limpiar_errores();
            return Err("Necesitas al menos 2 cuentas operativas registradas.".to_string());
        }
        let Some(origen) = self.cuenta_origen().cloned() else {
            self.operacion.limpiar_errores();
            return Err("Debes seleccionar una cuenta de origen.".to_string());
        };
        let Some(destino) = self.cuenta_destino().cloned() else {
            self.operacion.limpiar_errores();
            return Err("Debes seleccionar una cuenta de destino.".to_string());
        };

        if origen.id == destino.id {
            self.operacion.limpiar_errores();
            return Err("Elige una cuenta de destino distinta de la de origen.".into());
        }
        if !origen.misma_moneda(&destino.moneda) {
            self.operacion.limpiar_errores();
            return Err("Las cuentas deben tener la misma moneda.".into());
        }

        let (fecha, monto) = self.operacion.validar(&origen.moneda, cx)?;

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
                    "Registra dos cuentas operativas (no inversión) de la misma moneda para poder transferir.",
                    cx,
                ))
                .into_any_element();
        }
        let formato = self.store.read(cx).formato_numero();
        let origen = self.cuenta_origen();
        let destino = self.cuenta_destino();
        let moneda_operacion = origen.or(destino).map(|c| &c.moneda);
        let selector_deuda = destino.and_then(|d| self.render_selector_deuda(d, cx));

        v_flex()
            .gap_3()
            .child(fila_campos(
                v_flex()
                    .gap_1()
                    .child(form_field(
                        "Cuenta de origen",
                        self.render_selector_cuentas("trf-origen", self.origen_id, true, cx),
                        cx,
                    ))
                    .when_some(origen, |el, c| {
                        el.child(texto_saldo_cuenta(c, formato, cx))
                    }),
                v_flex()
                    .gap_1()
                    .child(form_field(
                        "Cuenta de destino",
                        self.render_selector_cuentas("trf-destino", self.destino_id, false, cx),
                        cx,
                    ))
                    .when_some(destino, |el, c| {
                        el.child(texto_saldo_cuenta(c, formato, cx))
                    }),
            ))
            .when_some(selector_deuda, |el, selector| el.child(selector))
            .child(self.operacion.fila_para_moneda(moneda_operacion, cx))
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
    abrir_dialog_formulario(
        "Transferir entre cuentas",
        ANCHO_FORMULARIO,
        ALTO_FORMULARIO,
        "Transferir",
        move |window, cx| cx.new(|cx| TransferenciaForm::new(store, window, cx)),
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
    abrir_dialog_formulario(
        "Registrar pago de deuda",
        ANCHO_FORMULARIO,
        ALTO_FORMULARIO,
        "Registrar pago",
        move |window, cx| {
            cx.new(|cx| TransferenciaForm::new_con_deuda(store, Some(&deuda), window, cx))
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Cuenta, CuentaId, Dinero, DireccionFlujo, EstadoTransaccion,
        Moneda, NaiveDate, TipoCuenta,
    };

    use super::cuentas_transferibles;

    #[test]
    fn cuentas_transferibles_excluye_cuentas_de_inversion() {
        let cop = Moneda {
            codigo: "COP".into(),
            decimales: 0,
        };
        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        let cuenta = |id, nombre: &str, tipo, moneda: &Moneda| Cuenta {
            id: CuentaId(id),
            nombre: nombre.into(),
            tipo,
            moneda: moneda.clone(),
            saldo: 0,
        };

        let cuentas_mixtas = vec![
            cuenta(1, "Banco COP", TipoCuenta::Banco, &cop),
            cuenta(2, "Banco USD", TipoCuenta::Banco, &usd),
            cuenta(3, "Efectivo COP", TipoCuenta::Efectivo, &cop),
            cuenta(4, "Fondo COP", TipoCuenta::Inversion, &cop),
        ];
        let transferibles = cuentas_transferibles(&cuentas_mixtas);
        assert_eq!(transferibles.len(), 3);
        assert!(
            transferibles
                .iter()
                .all(|c| c.tipo != TipoCuenta::Inversion)
        );
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn transferencia_inicia_sin_cuentas_y_exige_seleccion(cx: &mut gpui_kit::TestAppContext) {
        use gfp_dominio::entidades::NuevaCuenta;
        use gpui_kit::AppContext;
        use gpui_kit::component::Root;

        use super::TransferenciaForm;
        use crate::components::dialogs::FormularioDialog;
        use crate::test_support::abrir_store_en_memoria;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let (banco_id, efectivo_id) = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let banco = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Banco".into(),
                        tipo: TipoCuenta::Banco,
                        moneda: cop.clone(),
                        saldo: 500_000,
                    },
                    cx,
                )
                .unwrap();
            let efectivo = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Efectivo".into(),
                        tipo: TipoCuenta::Efectivo,
                        moneda: cop,
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            (banco.id, efectivo.id)
        });

        cx.update(gpui_kit::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });

        cx.update(|window, cx| {
            let form = cx.new(|cx| TransferenciaForm::new(store.clone(), window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.origen_id, None);
                assert_eq!(f.destino_id, None);

                f.operacion.establecer_monto("100000".into(), window, cx);
                assert!(f.guardar(cx).unwrap_err().contains("origen"));

                f.origen_id = Some(banco_id);
                assert!(f.guardar(cx).unwrap_err().contains("destino"));

                f.destino_id = Some(efectivo_id);
                assert!(f.guardar(cx).is_ok());
            });
        });

        store.read_with(cx, |s, _| {
            assert_eq!(s.cuenta(banco_id).unwrap().saldo, 400_000);
            assert_eq!(s.cuenta(efectivo_id).unwrap().saldo, 100_000);
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn pago_deuda_preselecciona_tarjeta_exige_origen_y_confirma_sin_enfocar_campos(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use std::cell::RefCell;
        use std::rc::Rc;

        use gfp_dominio::entidades::NuevaCuenta;
        use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
        use gpui_kit::component::Root;
        use gpui_kit::{AppContext, px, size};

        use super::TransferenciaForm;
        use crate::components::dialogs::{
            ALTO_FORMULARIO, ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario,
        };
        use crate::test_support::{
            abrir_contexto_modal, abrir_store_en_memoria, dibujar, pulsar_y_cerrar,
        };

        let (_tmp, store) = abrir_store_en_memoria(cx);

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
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1000.), px(800.)));

        let store_dialog = store.clone();
        let deuda_dialog = deuda.clone();
        let form_slot = Rc::new(RefCell::new(None));
        let form_capture = Rc::clone(&form_slot);
        padre.update(|window, cx| {
            abrir_dialog_formulario(
                "Registrar pago de deuda",
                ANCHO_FORMULARIO,
                ALTO_FORMULARIO,
                "Registrar pago",
                move |window, cx| {
                    let form = cx.new(|cx| {
                        TransferenciaForm::new_con_deuda(
                            store_dialog,
                            Some(&deuda_dialog),
                            window,
                            cx,
                        )
                    });
                    *form_capture.borrow_mut() = Some(form.clone());
                    form
                },
                window,
                cx,
            );
        });
        let mut modal = abrir_contexto_modal(cx, size(px(520.), px(520.)));
        let form = form_slot.borrow_mut().take().unwrap();

        // Conserva la tarjeta destino de la deuda, exige elegir origen y mantiene monto/descripción sugeridos.
        modal.update(|_, cx| {
            form.update(cx, |f, cx| {
                assert_eq!(f.destino_id, Some(visa_id));
                assert_eq!(f.origen_id, None);
                assert!(f.guardar(cx).unwrap_err().contains("origen"));
                f.origen_id = Some(banco_id);
                cx.notify();
            });
        });
        dibujar(&mut modal);

        // Sin hacer clic en ningún input (monto o descripción), pulsar el botón principal directamente.
        pulsar_y_cerrar(&mut modal, "dialog-form-guardar");
        assert_eq!(cx.windows().len(), 1);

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
