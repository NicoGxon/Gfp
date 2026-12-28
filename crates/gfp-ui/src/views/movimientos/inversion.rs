use super::campos::{CamposOperacion, etiqueta_cuenta, texto_saldo_cuenta};
use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda};
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    ALTO_FORMULARIO, ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario,
};
use crate::components::form::{
    desplegable_opcional, error_banner, fila_campos, form_field, segmentos, toggle_button,
};
use crate::format::{fecha_actual, formatear_dinero};
use crate::store::AppStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModoInversion {
    Aportar,
    Retirar,
}

pub struct InversionForm {
    store: Entity<AppStore>,
    modo: ModoInversion,
    cuentas_inversion: Vec<Cuenta>,
    cuentas_liquidas: Vec<Cuenta>,
    inversion_id: Option<CuentaId>,
    liquida_id: Option<CuentaId>,
    operacion: CamposOperacion,
    descripcion_input: Entity<InputState>,
    error: Option<String>,
}

impl InversionForm {
    pub fn new(
        store: Entity<AppStore>,
        cuenta_inversion_inicial: Option<CuentaId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (cuentas_inversion, cuentas_liquidas, formato_cfg) = {
            let s = store.read(cx);
            let mut inversiones = Vec::new();
            let mut liquidas = Vec::new();
            for c in s.cuentas() {
                if c.tipo.es_inversion() {
                    inversiones.push(c.clone());
                } else if c.tipo.es_liquida() {
                    liquidas.push(c.clone());
                }
            }
            (inversiones, liquidas, s.configuracion().formato.clone())
        };

        let inversion_id = cuenta_inversion_inicial
            .and_then(|id| cuentas_inversion.iter().find(|c| c.id == id).map(|c| c.id));

        let operacion =
            CamposOperacion::new(fecha_actual(), String::new(), formato_cfg, window, cx);

        let descripcion_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Ej. Aporte mensual ETF, CDT, rescate parcial...")
        });

        Self {
            store,
            modo: ModoInversion::Aportar,
            cuentas_inversion,
            cuentas_liquidas,
            inversion_id,
            liquida_id: None,
            operacion,
            descripcion_input,
            error: None,
        }
    }

    fn cuenta_inversion_actual(&self) -> Option<&Cuenta> {
        let id = self.inversion_id?;
        self.cuentas_inversion.iter().find(|c| c.id == id)
    }

    fn cuentas_liquidas_compatibles<'a>(
        &'a self,
        moneda: &'a Moneda,
    ) -> impl Iterator<Item = &'a Cuenta> {
        self.cuentas_liquidas
            .iter()
            .filter(move |c| c.misma_moneda(moneda))
    }

    fn cuenta_liquida_actual(&self) -> Option<&Cuenta> {
        let id = self.liquida_id?;
        let liquida = self.cuentas_liquidas.iter().find(|c| c.id == id)?;
        match self.cuenta_inversion_actual() {
            Some(inv) if !liquida.misma_moneda(&inv.moneda) => None,
            _ => Some(liquida),
        }
    }

    fn seleccionar_inversion(&mut self, nuevo_id: CuentaId) {
        if self.inversion_id == Some(nuevo_id) {
            return;
        }
        self.inversion_id = Some(nuevo_id);
        if self.cuenta_liquida_actual().is_none() {
            self.liquida_id = None;
        }
        self.operacion.limpiar_errores();
        self.error = None;
    }

    fn cambiar_modo(&mut self, modo: ModoInversion, cx: &mut Context<Self>) {
        if self.modo != modo {
            self.modo = modo;
            self.error = None;
            cx.notify();
        }
    }

    fn render_selector_modo(&self, cx: &Context<Self>) -> impl IntoElement {
        let aportar = self.modo == ModoInversion::Aportar;
        let retirar = self.modo == ModoInversion::Retirar;

        segmentos(cx)
            .child(
                toggle_button(
                    "inv-modo-aportar",
                    "Aportar",
                    Some(IconName::TrendingUp),
                    aportar,
                    cx.listener(|this, _, _, cx| this.cambiar_modo(ModoInversion::Aportar, cx)),
                )
                .debug_selector(|| "inv-modo-aportar".into())
                .flex_1(),
            )
            .child(
                toggle_button(
                    "inv-modo-retirar",
                    "Retirar",
                    Some(IconName::ArrowDownLeft),
                    retirar,
                    cx.listener(|this, _, _, cx| this.cambiar_modo(ModoInversion::Retirar, cx)),
                )
                .debug_selector(|| "inv-modo-retirar".into())
                .flex_1(),
            )
    }

    fn render_campo_inversion(
        &self,
        etiqueta: &'static str,
        actual: Option<&Cuenta>,
        formato: FormatoNumero,
        cx: &Context<Self>,
    ) -> AnyElement {
        let opciones = self
            .cuentas_inversion
            .iter()
            .map(|c| (c.id, etiqueta_cuenta(c)))
            .collect();

        v_flex()
            .gap_1()
            .child(form_field(
                etiqueta,
                desplegable_opcional(
                    "inv-cuenta-inversion",
                    "Seleccionar inversión…",
                    opciones,
                    actual.map(|c| c.id),
                    |this: &mut Self, id| this.seleccionar_inversion(id),
                    cx,
                ),
                cx,
            ))
            .when_some(actual, |el, c| el.child(texto_saldo_cuenta(c, formato, cx)))
            .into_any_element()
    }

    fn render_campo_liquida(
        &self,
        etiqueta: &'static str,
        inv: Option<&Cuenta>,
        actual: Option<&Cuenta>,
        formato: FormatoNumero,
        cx: &Context<Self>,
    ) -> AnyElement {
        let opciones: Vec<(CuentaId, String)> = match inv {
            Some(inv) => self
                .cuentas_liquidas_compatibles(&inv.moneda)
                .map(|c| (c.id, etiqueta_cuenta(c)))
                .collect(),
            None => self
                .cuentas_liquidas
                .iter()
                .map(|c| (c.id, etiqueta_cuenta(c)))
                .collect(),
        };

        if opciones.is_empty() {
            let mensaje = match inv {
                Some(inv) => format!(
                    "No hay cuentas de Banco o Efectivo en {}.",
                    inv.moneda.codigo
                ),
                None => "No hay cuentas de Banco o Efectivo registradas.".to_string(),
            };
            return form_field(etiqueta, error_banner(mensaje, cx), cx).into_any_element();
        }

        v_flex()
            .gap_1()
            .child(form_field(
                etiqueta,
                desplegable_opcional(
                    "inv-cuenta-liquida",
                    "Seleccionar cuenta…",
                    opciones,
                    actual.map(|c| c.id),
                    |this: &mut Self, id| {
                        this.liquida_id = Some(id);
                        this.error = None;
                    },
                    cx,
                ),
                cx,
            ))
            .when_some(actual, |el, c| el.child(texto_saldo_cuenta(c, formato, cx)))
            .into_any_element()
    }
}

impl FormularioDialog for InversionForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        if self.cuentas_inversion.is_empty() {
            self.operacion.limpiar_errores();
            return Err("Registra una cuenta de inversión para realizar esta operación.".into());
        }
        let Some(inversion) = self.cuenta_inversion_actual().cloned() else {
            self.operacion.limpiar_errores();
            return Err("Debes seleccionar una cuenta de inversión.".into());
        };
        if self
            .cuentas_liquidas_compatibles(&inversion.moneda)
            .next()
            .is_none()
        {
            self.operacion.limpiar_errores();
            return Err(format!(
                "Registra una cuenta de Banco o Efectivo en {} para operar con «{}».",
                inversion.moneda.codigo, inversion.nombre
            ));
        }
        let Some(liquida) = self.cuenta_liquida_actual().cloned() else {
            self.operacion.limpiar_errores();
            let rol = match self.modo {
                ModoInversion::Aportar => "de origen",
                ModoInversion::Retirar => "de destino",
            };
            return Err(format!("Debes seleccionar una cuenta {rol}."));
        };

        let (fecha, monto) = self.operacion.validar(&inversion.moneda, cx)?;
        let descripcion = self.descripcion_input.read(cx).value().trim().to_string();

        let (origen_id, destino_id) = match self.modo {
            ModoInversion::Aportar => (liquida.id, inversion.id),
            ModoInversion::Retirar => (inversion.id, liquida.id),
        };

        let solicitud = SolicitudTransferencia {
            origen_id,
            destino_id,
            fecha,
            monto,
            descripcion,
            deuda_id: None,
        };

        let modo = self.modo;
        self.store
            .update(cx, |s, cx| s.transferir(solicitud, cx))
            .map(|(salida, _)| {
                let monto_fmt = formatear_dinero(
                    salida.monto.monto,
                    &salida.monto.moneda,
                    self.store.read(cx).formato_numero(),
                );
                match modo {
                    ModoInversion::Aportar => {
                        format!("Inversión registrada ({monto_fmt}) en «{}».", inversion.nombre)
                    }
                    ModoInversion::Retirar => {
                        format!(
                            "Retiro de inversión registrado ({monto_fmt}) hacia «{}».",
                            liquida.nombre
                        )
                    }
                }
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error.filter(|_| !self.operacion.tiene_errores());
        cx.notify();
    }
}

impl Render for InversionForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.cuentas_inversion.is_empty() {
            return v_flex()
                .py_2()
                .child(error_banner(
                    "Crea una cuenta de tipo Inversión en Cuentas para aportar o retirar fondos.",
                    cx,
                ))
                .into_any_element();
        }

        let inv = self.cuenta_inversion_actual();
        let liq = self.cuenta_liquida_actual();
        let moneda = inv.or(liq).map(|c| &c.moneda);
        let formato = self.store.read(cx).formato_numero();
        let (izquierda, derecha) = match self.modo {
            ModoInversion::Aportar => (
                self.render_campo_liquida("Cuenta de origen", inv, liq, formato, cx),
                self.render_campo_inversion("Cuenta de inversión", inv, formato, cx),
            ),
            ModoInversion::Retirar => (
                self.render_campo_inversion("Cuenta de inversión", inv, formato, cx),
                self.render_campo_liquida("Cuenta de destino", inv, liq, formato, cx),
            ),
        };

        let ayuda_modo = match self.modo {
            ModoInversion::Aportar => {
                "Mueve fondos desde una cuenta de Banco o Efectivo hacia tu cuenta de inversión."
            }
            ModoInversion::Retirar => {
                "Retira fondos desde tu cuenta de inversión hacia una cuenta de Banco o Efectivo."
            }
        };

        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(form_field("Operación", self.render_selector_modo(cx), cx))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(ayuda_modo),
                    ),
            )
            .child(fila_campos(izquierda, derecha))
            .child(self.operacion.fila_para_moneda(moneda, cx))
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

pub(crate) fn abrir_dialog_inversion(
    store: Entity<AppStore>,
    cuenta_inversion_inicial: Option<CuentaId>,
    window: &mut Window,
    cx: &mut App,
) {
    abrir_dialog_formulario(
        "Operación de inversión",
        ANCHO_FORMULARIO,
        ALTO_FORMULARIO,
        "Registrar operación",
        move |window, cx| {
            cx.new(|cx| InversionForm::new(store, cuenta_inversion_inicial, window, cx))
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn inversion_inicia_vacia_sin_preseleccion_y_conserva_inversion_explicita(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gfp_dominio::entidades::{NuevaCuenta, TipoCuenta};
        use gpui_kit::AppContext;
        use gpui_kit::component::Root;

        use super::InversionForm;
        use crate::components::dialogs::FormularioDialog;
        use crate::test_support::abrir_store_en_memoria;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let (banco_id, fondo_id) = store.update(cx, |s, cx| {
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
            let fondo = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "CDT COP".into(),
                        tipo: TipoCuenta::Inversion,
                        moneda: cop,
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            (banco.id, fondo.id)
        });

        cx.update(gpui_kit::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });

        // Sin preselección inicia con ambas cuentas vacías y exige seleccionar ambas.
        cx.update(|window, cx| {
            let form = cx.new(|cx| InversionForm::new(store.clone(), None, window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.inversion_id, None);
                assert_eq!(f.liquida_id, None);
                f.operacion.establecer_monto("100000".into(), window, cx);
                assert!(f.guardar(cx).unwrap_err().contains("inversión"));

                f.seleccionar_inversion(fondo_id);
                assert_eq!(f.liquida_id, None);
                assert!(f.guardar(cx).unwrap_err().contains("origen"));

                f.liquida_id = Some(banco_id);
                assert!(f.guardar(cx).is_ok());
            });
        });

        // Con cuenta de inversión explícita (desde tarjeta de Cuentas) solo preselecciona esa inversión.
        cx.update(|window, cx| {
            let form = cx.new(|cx| InversionForm::new(store.clone(), Some(fondo_id), window, cx));
            form.read_with(cx, |f, _| {
                assert_eq!(f.inversion_id, Some(fondo_id));
                assert_eq!(f.liquida_id, None);
            });
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn aportar_y_retirar_inversion_actualizan_saldos_y_descripciones(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use std::cell::RefCell;
        use std::rc::Rc;

        use gfp_dominio::entidades::{NuevaCuenta, TipoCuenta};
        use gpui_kit::component::Root;
        use gpui_kit::{AppContext, px, size};

        use super::{InversionForm, ModoInversion};
        use crate::components::dialogs::{
            ALTO_FORMULARIO, ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario,
        };
        use crate::test_support::{
            abrir_contexto_modal, abrir_store_en_memoria, dibujar, pulsar, pulsar_y_cerrar,
        };

        let (_tmp, store) = abrir_store_en_memoria(cx);

        let (banco_id, fondo_id) = store.update(cx, |s, cx| {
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
            // Tarjeta en misma moneda que debe quedar excluida de las contrapartes líquidas.
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Visa".into(),
                    tipo: TipoCuenta::TarjetaCredito,
                    moneda: cop.clone(),
                    saldo: 0,
                },
                cx,
            )
            .unwrap();
            let fondo = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Fondo S&P 500".into(),
                        tipo: TipoCuenta::Inversion,
                        moneda: cop,
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            (banco.id, fondo.id)
        });

        cx.update(gpui_kit::init);
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1000.), px(800.)));

        // 1. Aportar 400_000 desde Banco hacia Fondo S&P 500.
        let store_aporte = store.clone();
        padre.update(|window, cx| {
            abrir_dialog_formulario(
                "Operación de inversión",
                ANCHO_FORMULARIO,
                ALTO_FORMULARIO,
                "Registrar operación",
                move |window, cx| {
                    let form = cx.new(|cx| {
                        InversionForm::new(store_aporte, Some(fondo_id), window, cx)
                    });
                    form.update(cx, |f, cx| {
                        assert_eq!(f.modo, ModoInversion::Aportar);
                        assert_eq!(f.cuentas_liquidas.len(), 1);
                        assert_eq!(f.inversion_id, Some(fondo_id));
                        assert_eq!(f.liquida_id, None);
                        f.liquida_id = Some(banco_id);
                        f.operacion.establecer_monto("400000".into(), window, cx);
                        f.descripcion_input.update(cx, |input, cx| {
                            input.replace_all("Aporte mensual", window, cx);
                        });
                    });
                    form
                },
                window,
                cx,
            );
        });
        let mut modal_aporte = abrir_contexto_modal(padre, size(px(520.), px(520.)));
        pulsar_y_cerrar(&mut modal_aporte, "dialog-form-guardar");
        assert_eq!(padre.windows().len(), 1);

        store.read_with(padre, |s, _| {
            assert_eq!(s.cuenta(banco_id).unwrap().saldo, 600_000);
            assert_eq!(s.cuenta(fondo_id).unwrap().saldo, 400_000);
            let movs = s.movimientos();
            assert_eq!(movs.len(), 2);
            assert_eq!(movs[0].descripcion, "Inversión en Fondo S&P 500: Aporte mensual");
            assert_eq!(movs[1].descripcion, "Aporte desde Banco: Aporte mensual");
        });

        // 2. Retirar 150_000 desde Fondo S&P 500 hacia Banco usando el toggle "Retirar".
        let store_retiro = store.clone();
        let form_retiro_slot = Rc::new(RefCell::new(None));
        let form_retiro_capture = Rc::clone(&form_retiro_slot);
        padre.update(|window, cx| {
            abrir_dialog_formulario(
                "Operación de inversión",
                ANCHO_FORMULARIO,
                ALTO_FORMULARIO,
                "Registrar operación",
                move |window, cx| {
                    let form = cx.new(|cx| {
                        InversionForm::new(store_retiro, Some(fondo_id), window, cx)
                    });
                    *form_retiro_capture.borrow_mut() = Some(form.clone());
                    form
                },
                window,
                cx,
            );
        });
        let mut modal_retiro = abrir_contexto_modal(padre, size(px(520.), px(520.)));
        let form_retiro = form_retiro_slot
            .borrow_mut()
            .take()
            .expect("debe haber construido el formulario de retiro");
        pulsar(&mut modal_retiro, "inv-modo-retirar");

        // Primero intentar retirar sin cuenta destino o más del saldo disponible -> error sin modificar saldos.
        modal_retiro.update(|window, cx| {
            form_retiro.update(cx, |f, cx| {
                assert_eq!(f.modo, ModoInversion::Retirar);
                f.operacion.establecer_monto("150000".into(), window, cx);
                assert!(f.guardar(cx).unwrap_err().contains("destino"));
                f.liquida_id = Some(banco_id);
                f.operacion.establecer_monto("500000".into(), window, cx);
                assert!(f.guardar(cx).is_err());
                f.operacion.establecer_monto("150000".into(), window, cx);
            });
        });
        dibujar(&mut modal_retiro);
        pulsar_y_cerrar(&mut modal_retiro, "dialog-form-guardar");
        assert_eq!(padre.windows().len(), 1);

        store.read_with(cx, |s, _| {
            assert_eq!(s.cuenta(banco_id).unwrap().saldo, 750_000);
            assert_eq!(s.cuenta(fondo_id).unwrap().saldo, 250_000);
            let movs = s.movimientos();
            assert_eq!(movs.len(), 4);
            assert_eq!(movs[2].descripcion, "Retiro hacia Banco");
            assert_eq!(movs[3].descripcion, "Retiro desde Fondo S&P 500");
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn seleccionar_inversion_actualiza_contraparte_y_rechaza_sin_liquida(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gfp_dominio::entidades::{NuevaCuenta, TipoCuenta};
        use gpui_kit::AppContext;
        use gpui_kit::component::Root;

        use super::InversionForm;
        use crate::components::dialogs::FormularioDialog;
        use crate::test_support::abrir_store_en_memoria;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let (efectivo_id, fondo_cop_1, fondo_cop_2, fondo_usd) = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
            let efectivo = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Efectivo".into(),
                        tipo: TipoCuenta::Efectivo,
                        moneda: cop.clone(),
                        saldo: 200_000,
                    },
                    cx,
                )
                .unwrap();
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop.clone(),
                    saldo: 500_000,
                },
                cx,
            )
            .unwrap();
            let fondo_cop_1 = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "CDT 1".into(),
                        tipo: TipoCuenta::Inversion,
                        moneda: cop.clone(),
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            let fondo_cop_2 = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "CDT 2".into(),
                        tipo: TipoCuenta::Inversion,
                        moneda: cop,
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            let fondo_usd = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "ETF USD".into(),
                        tipo: TipoCuenta::Inversion,
                        moneda: usd,
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            (efectivo.id, fondo_cop_1.id, fondo_cop_2.id, fondo_usd.id)
        });

        cx.update(gpui_kit::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });

        cx.update(|window, cx| {
            let form = cx.new(|cx| InversionForm::new(store.clone(), Some(fondo_cop_1), window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.inversion_id, Some(fondo_cop_1));
                assert_eq!(f.liquida_id, None);

                // Al cambiar a otra inversión en la misma moneda se conserva la líquida elegida.
                f.liquida_id = Some(efectivo_id);
                f.seleccionar_inversion(fondo_cop_2);
                assert_eq!(f.inversion_id, Some(fondo_cop_2));
                assert_eq!(f.liquida_id, Some(efectivo_id));

                // Provocar un error de monto y cambiar a inversión en USD sin contraparte líquida.
                f.operacion.establecer_monto("12.50".into(), window, cx);
                assert!(f.guardar(cx).is_err());
                assert!(f.operacion.tiene_errores());

                f.seleccionar_inversion(fondo_usd);
                assert_eq!(f.inversion_id, Some(fondo_usd));
                assert_eq!(f.liquida_id, None);
                assert!(!f.operacion.tiene_errores());

                let err = f.guardar(cx).unwrap_err();
                assert!(err.contains("USD"));

                // Al volver a una inversión en COP no autoselecciona contraparte líquida.
                f.seleccionar_inversion(fondo_cop_1);
                assert_eq!(f.liquida_id, None);
            });
        });
    }
}
