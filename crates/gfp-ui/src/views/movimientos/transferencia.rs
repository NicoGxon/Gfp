use super::campos::CamposOperacion;
use chrono::Local;
use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{Cuenta, Movimiento, MovimientoId, ProgresoDeuda, TipoCuenta};
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario};
use crate::components::form::{desplegable, error_banner, fila_campos, form_field};
use crate::format::{
    etiqueta_conteo_pagos, formatear_dinero, formatear_monto_editable, sugerir_descripcion_pago,
};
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
            let cuentas = cuentas_transferibles(s.cuentas());
            let formato_cfg = s.configuracion().formato.clone();

            if let Some(deuda) = deuda_inicial {
                let (origen_idx, destino_idx) = seleccionar_cuentas_para_deuda(&cuentas, deuda);
                let progreso = s.progreso_deuda(deuda);
                let (monto_str, desc_str) =
                    sugerencia_pago_deuda(deuda, progreso, formato_cfg.formato_numero);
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
                let (origen_idx, destino_idx) = seleccionar_cuentas_por_defecto(&cuentas);
                (
                    cuentas,
                    formato_cfg,
                    String::new(),
                    String::new(),
                    origen_idx,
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

pub(super) fn cuentas_transferibles(cuentas: &[Cuenta]) -> Vec<Cuenta> {
    cuentas
        .iter()
        .filter(|c| c.tipo != TipoCuenta::Inversion)
        .cloned()
        .collect()
}

pub(super) fn puede_transferir_entre_cuentas(cuentas: &[Cuenta]) -> bool {
    cuentas
        .iter()
        .filter(|c| c.tipo != TipoCuenta::Inversion)
        .count()
        >= 2
}

fn seleccionar_cuentas_para_deuda(cuentas: &[Cuenta], deuda: &Movimiento) -> (usize, usize) {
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
    (origen_idx, destino_idx)
}

fn seleccionar_cuentas_por_defecto(cuentas: &[Cuenta]) -> (usize, usize) {
    let destino_idx = cuentas
        .first()
        .and_then(|origen| {
            cuentas
                .iter()
                .position(|c| c.id != origen.id && c.moneda == origen.moneda)
        })
        .unwrap_or(usize::from(cuentas.len() > 1));
    (0, destino_idx)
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
        let (Some(origen), Some(destino)) = (
            self.cuentas.get(self.origen_idx).cloned(),
            self.cuentas.get(self.destino_idx).cloned(),
        ) else {
            return Err("Necesitas al menos 2 cuentas operativas registradas.".to_string());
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
                    "Registra dos cuentas operativas (no inversión) de la misma moneda para poder transferir.",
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

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate, TipoCuenta,
    };

    use super::{
        cuentas_transferibles, puede_transferir_entre_cuentas, seleccionar_cuentas_para_deuda,
        seleccionar_cuentas_por_defecto,
    };

    #[test]
    fn seleccionar_cuentas_prioriza_cuenta_liquida_de_misma_moneda() {
        use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, Movimiento, MovimientoId};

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
        let deuda = Movimiento {
            id: MovimientoId(10),
            fecha: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            monto: Dinero {
                monto: 100_000,
                moneda: cop.clone(),
            },
            cuenta_id: CuentaId(2),
            categoria_id: None,
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Compra".into(),
            estado: EstadoTransaccion::Pendiente,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales: Some(2),
        };

        // Prefiere Banco/Efectivo de la misma moneda sobre otra tarjeta de crédito.
        let cuentas_con_banco = vec![
            cuenta(1, "Master", TipoCuenta::TarjetaCredito, &cop),
            cuenta(2, "Visa", TipoCuenta::TarjetaCredito, &cop),
            cuenta(3, "Ahorros USD", TipoCuenta::Banco, &usd),
            cuenta(4, "Banco COP", TipoCuenta::Banco, &cop),
        ];
        assert_eq!(
            seleccionar_cuentas_para_deuda(&cuentas_con_banco, &deuda),
            (3, 1)
        );

        // Si no hay cuenta líquida de la misma moneda, cae a otra tarjeta compatible.
        let cuentas_solo_tarjetas = vec![
            cuenta(1, "Master", TipoCuenta::TarjetaCredito, &cop),
            cuenta(2, "Visa", TipoCuenta::TarjetaCredito, &cop),
            cuenta(3, "Ahorros USD", TipoCuenta::Banco, &usd),
        ];
        assert_eq!(
            seleccionar_cuentas_para_deuda(&cuentas_solo_tarjetas, &deuda),
            (0, 1)
        );

        // Selección por defecto empareja la primera cuenta con la siguiente de su misma moneda.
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
        assert_eq!(seleccionar_cuentas_por_defecto(&transferibles), (0, 2));

        // Con una sola cuenta operativa y una de inversión no se habilita Transferir.
        let solo_banco_e_inversion = vec![
            cuenta(1, "Banco COP", TipoCuenta::Banco, &cop),
            cuenta(2, "Fondo COP", TipoCuenta::Inversion, &cop),
        ];
        assert!(!puede_transferir_entre_cuentas(&solo_banco_e_inversion));
        assert!(puede_transferir_entre_cuentas(&cuentas_mixtas));
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn confirmar_pago_deuda_funciona_al_primer_clic_sin_enfocar_campos(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gfp_dominio::entidades::NuevaCuenta;
        use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
        use gpui_kit::component::Root;
        use gpui_kit::{AppContext, px, size};

        use super::abrir_dialog_pago_deuda;
        use crate::test_support::{abrir_store_en_memoria, dibujar, pulsar};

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
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        cx.simulate_resize(size(px(1000.), px(800.)));

        let store_dialog = store.clone();
        let deuda_dialog = deuda.clone();
        cx.update(|window, cx| {
            abrir_dialog_pago_deuda(store_dialog, deuda_dialog, window, cx);
        });
        dibujar(cx);

        // Sin hacer clic en ningún input (monto o descripción), pulsar el botón principal directamente.
        pulsar(cx, "dialog-form-guardar");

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
