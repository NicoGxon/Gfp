use super::campos::CamposOperacion;
use chrono::Local;
use gfp_dominio::entidades::{Cuenta, CuentaId, TipoCuenta};
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario};
use crate::components::form::{
    desplegable, error_banner, fila_campos, form_field, segmentos, toggle_button,
};
use crate::format::formatear_dinero;
use crate::store::AppStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModoInversion {
    Aportar,
    Retirar,
}

pub(crate) fn es_cuenta_liquida(tipo: &TipoCuenta) -> bool {
    matches!(tipo, TipoCuenta::Banco | TipoCuenta::Efectivo)
}

pub(crate) fn hay_cuentas_inversion(cuentas: &[Cuenta]) -> bool {
    cuentas.iter().any(|c| c.tipo == TipoCuenta::Inversion)
}

pub(crate) fn puede_operar_cuenta_inversion(cuentas: &[Cuenta], inversion: &Cuenta) -> bool {
    inversion.tipo == TipoCuenta::Inversion
        && cuentas
            .iter()
            .any(|c| es_cuenta_liquida(&c.tipo) && c.moneda.codigo == inversion.moneda.codigo)
}

pub(crate) fn puede_operar_inversion(cuentas: &[Cuenta]) -> bool {
    cuentas
        .iter()
        .any(|c| puede_operar_cuenta_inversion(cuentas, c))
}

pub(crate) fn motivo_inversion_no_disponible(cuentas: &[Cuenta]) -> Option<&'static str> {
    if !hay_cuentas_inversion(cuentas) {
        Some("Crea una cuenta de tipo Inversión en Cuentas primero")
    } else if !puede_operar_inversion(cuentas) {
        Some("Registra una cuenta de Banco o Efectivo en la misma moneda de tu inversión")
    } else {
        None
    }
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
            let todas = s.cuentas();
            let inversiones = todas
                .iter()
                .filter(|c| c.tipo == TipoCuenta::Inversion)
                .cloned()
                .collect::<Vec<_>>();
            let liquidas = todas
                .iter()
                .filter(|c| es_cuenta_liquida(&c.tipo))
                .cloned()
                .collect::<Vec<_>>();
            (inversiones, liquidas, s.configuracion().formato.clone())
        };

        let (inversion_id, liquida_id) = seleccionar_cuentas_iniciales(
            &cuentas_inversion,
            &cuentas_liquidas,
            cuenta_inversion_inicial,
        );

        let operacion = CamposOperacion::new(
            Local::now().date_naive(),
            String::new(),
            formato_cfg,
            window,
            cx,
        );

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
            liquida_id,
            operacion,
            descripcion_input,
            error: None,
        }
    }

    fn cuenta_inversion_actual(&self) -> Option<&Cuenta> {
        let id = self.inversion_id?;
        self.cuentas_inversion.iter().find(|c| c.id == id)
    }

    fn cuentas_liquidas_compatibles(&self) -> Vec<&Cuenta> {
        let Some(inv) = self.cuenta_inversion_actual() else {
            return Vec::new();
        };
        self.cuentas_liquidas
            .iter()
            .filter(|c| c.moneda.codigo == inv.moneda.codigo)
            .collect()
    }

    fn cuenta_liquida_actual(&self) -> Option<&Cuenta> {
        let id = self.liquida_id?;
        self.cuentas_liquidas_compatibles()
            .into_iter()
            .find(|c| c.id == id)
    }

    fn seleccionar_inversion(&mut self, nuevo_id: CuentaId) {
        if self.inversion_id == Some(nuevo_id) {
            return;
        }
        self.inversion_id = Some(nuevo_id);
        let moneda = self
            .cuentas_inversion
            .iter()
            .find(|c| c.id == nuevo_id)
            .map(|c| c.moneda.codigo.as_str());
        let liquida_sigue_siendo_valida = moneda.is_some_and(|codigo| {
            self.liquida_id.is_some_and(|liq_id| {
                self.cuentas_liquidas
                    .iter()
                    .any(|c| c.id == liq_id && c.moneda.codigo == codigo)
            })
        });
        if !liquida_sigue_siendo_valida {
            self.liquida_id = moneda
                .and_then(|codigo| primera_liquida_compatible(&self.cuentas_liquidas, codigo));
        }
        self.error = None;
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
                    cx.listener(|this, _, _, cx| {
                        this.modo = ModoInversion::Aportar;
                        this.error = None;
                        cx.notify();
                    }),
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
                    cx.listener(|this, _, _, cx| {
                        this.modo = ModoInversion::Retirar;
                        this.error = None;
                        cx.notify();
                    }),
                )
                .debug_selector(|| "inv-modo-retirar".into())
                .flex_1(),
            )
    }

    fn render_campo_inversion(&self, etiqueta: &'static str, cx: &Context<Self>) -> AnyElement {
        let formato = self.store.read(cx).formato_numero();
        let opciones = self
            .cuentas_inversion
            .iter()
            .map(|c| (c.id, format!("{} ({})", c.nombre, c.moneda.codigo)))
            .collect();
        let seleccionada = self.inversion_id.unwrap_or(self.cuentas_inversion[0].id);
        let saldo = self.cuenta_inversion_actual().map(|c| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "Saldo: {}",
                    formatear_dinero(c.saldo, &c.moneda, formato)
                ))
        });

        v_flex()
            .gap_1()
            .child(form_field(
                etiqueta,
                desplegable(
                    "inv-cuenta-inversion",
                    opciones,
                    seleccionada,
                    |this: &mut Self, id| this.seleccionar_inversion(id),
                    cx,
                ),
                cx,
            ))
            .when_some(saldo, |el, texto| el.child(texto))
            .into_any_element()
    }

    fn render_campo_liquida(&self, etiqueta: &'static str, cx: &Context<Self>) -> AnyElement {
        let compatibles = self.cuentas_liquidas_compatibles();
        let Some(inv) = self.cuenta_inversion_actual() else {
            return div().into_any_element();
        };
        if compatibles.is_empty() {
            return form_field(
                etiqueta,
                error_banner(
                    format!(
                        "No hay cuentas de Banco o Efectivo en {}.",
                        inv.moneda.codigo
                    ),
                    cx,
                ),
                cx,
            )
            .into_any_element();
        }

        let formato = self.store.read(cx).formato_numero();
        let opciones = compatibles
            .iter()
            .map(|c| (c.id, format!("{} ({})", c.nombre, c.moneda.codigo)))
            .collect();
        let seleccionada = self
            .cuenta_liquida_actual()
            .map(|c| c.id)
            .unwrap_or(compatibles[0].id);
        let saldo = self.cuenta_liquida_actual().map(|c| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "Saldo: {}",
                    formatear_dinero(c.saldo, &c.moneda, formato)
                ))
        });

        v_flex()
            .gap_1()
            .child(form_field(
                etiqueta,
                desplegable(
                    "inv-cuenta-liquida",
                    opciones,
                    seleccionada,
                    |this: &mut Self, id| {
                        this.liquida_id = Some(id);
                        this.error = None;
                    },
                    cx,
                ),
                cx,
            ))
            .when_some(saldo, |el, texto| el.child(texto))
            .into_any_element()
    }
}

fn primera_liquida_compatible(cuentas_liquidas: &[Cuenta], codigo_moneda: &str) -> Option<CuentaId> {
    cuentas_liquidas
        .iter()
        .find(|c| c.moneda.codigo == codigo_moneda && c.tipo == TipoCuenta::Banco)
        .or_else(|| {
            cuentas_liquidas
                .iter()
                .find(|c| c.moneda.codigo == codigo_moneda)
        })
        .map(|c| c.id)
}

fn seleccionar_cuentas_iniciales(
    cuentas_inversion: &[Cuenta],
    cuentas_liquidas: &[Cuenta],
    inversion_inicial: Option<CuentaId>,
) -> (Option<CuentaId>, Option<CuentaId>) {
    let inversion = inversion_inicial
        .and_then(|id| cuentas_inversion.iter().find(|c| c.id == id))
        .or_else(|| {
            cuentas_inversion.iter().find(|inv| {
                primera_liquida_compatible(cuentas_liquidas, &inv.moneda.codigo).is_some()
            })
        })
        .or_else(|| cuentas_inversion.first());

    let Some(inv) = inversion else {
        return (None, None);
    };
    let liquida = primera_liquida_compatible(cuentas_liquidas, &inv.moneda.codigo);
    (Some(inv.id), liquida)
}

impl FormularioDialog for InversionForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let Some(inversion) = self.cuenta_inversion_actual().cloned() else {
            return Err("Registra una cuenta de inversión para realizar esta operación.".into());
        };
        let Some(liquida) = self.cuenta_liquida_actual().cloned() else {
            return Err(format!(
                "Registra una cuenta de Banco o Efectivo en {} para operar con «{}».",
                inversion.moneda.codigo, inversion.nombre
            ));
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

        let etiqueta_monto = match self.cuenta_inversion_actual() {
            Some(c) => format!("Monto ({})", c.moneda.codigo),
            None => "Monto".to_string(),
        };

        let (izquierda, derecha) = match self.modo {
            ModoInversion::Aportar => (
                self.render_campo_liquida("Cuenta de origen", cx),
                self.render_campo_inversion("Cuenta de inversión", cx),
            ),
            ModoInversion::Retirar => (
                self.render_campo_inversion("Cuenta de inversión", cx),
                self.render_campo_liquida("Cuenta de destino", cx),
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

pub(crate) fn abrir_dialog_inversion(
    store: Entity<AppStore>,
    cuenta_inversion_inicial: Option<CuentaId>,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| InversionForm::new(store, cuenta_inversion_inicial, window, cx));
    abrir_dialog_formulario(
        "Operación de inversión",
        ANCHO_FORMULARIO,
        "Registrar operación",
        form,
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, TipoCuenta};

    use super::{
        es_cuenta_liquida, hay_cuentas_inversion, puede_operar_cuenta_inversion,
        puede_operar_inversion, seleccionar_cuentas_iniciales,
    };

    #[test]
    fn seleccion_inversion_excluye_tarjetas_y_prioriza_banco_compatible() {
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

        let visa = cuenta(1, "Visa", TipoCuenta::TarjetaCredito, &cop);
        let efectivo = cuenta(2, "Efectivo", TipoCuenta::Efectivo, &cop);
        let banco = cuenta(3, "Banco", TipoCuenta::Banco, &cop);
        let fondo_usd = cuenta(4, "ETF USD", TipoCuenta::Inversion, &usd);
        let fondo_cop = cuenta(5, "CDT COP", TipoCuenta::Inversion, &cop);

        assert!(!es_cuenta_liquida(&TipoCuenta::TarjetaCredito));
        assert!(!es_cuenta_liquida(&TipoCuenta::Inversion));
        assert!(es_cuenta_liquida(&TipoCuenta::Banco));
        assert!(es_cuenta_liquida(&TipoCuenta::Efectivo));

        // Con tarjeta de crédito + inversión en misma moneda NO se puede operar.
        let solo_tarjeta_e_inv = vec![visa.clone(), fondo_cop.clone()];
        assert!(hay_cuentas_inversion(&solo_tarjeta_e_inv));
        assert!(!puede_operar_inversion(&solo_tarjeta_e_inv));
        assert!(!puede_operar_cuenta_inversion(&solo_tarjeta_e_inv, &fondo_cop));

        // Con efectivo, banco e inversiones en distintas monedas prioriza inversión compatible y Banco.
        let todas = vec![
            visa,
            efectivo.clone(),
            banco.clone(),
            fondo_usd.clone(),
            fondo_cop.clone(),
        ];
        assert!(puede_operar_inversion(&todas));
        assert!(!puede_operar_cuenta_inversion(&todas, &fondo_usd));
        assert!(puede_operar_cuenta_inversion(&todas, &fondo_cop));

        let inversiones = vec![fondo_usd.clone(), fondo_cop.clone()];
        let liquidas = vec![efectivo, banco];

        // Sin preselección salta la inversión USD sin contraparte y elige CDT COP + Banco.
        assert_eq!(
            seleccionar_cuentas_iniciales(&inversiones, &liquidas, None),
            (Some(fondo_cop.id), Some(CuentaId(3)))
        );

        // Con preselección explícita respeta la cuenta elegida aunque no tenga contraparte líquida.
        assert_eq!(
            seleccionar_cuentas_iniciales(&inversiones, &liquidas, Some(fondo_usd.id)),
            (Some(fondo_usd.id), None)
        );
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn aportar_y_retirar_inversion_actualizan_saldos_y_descripciones(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gfp_dominio::entidades::NuevaCuenta;
        use gpui_kit::component::Root;
        use gpui_kit::{AppContext, px, size};

        use super::{InversionForm, ModoInversion};
        use crate::components::dialogs::{
            ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_formulario,
        };
        use crate::test_support::{abrir_store_en_memoria, dibujar, pulsar};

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
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        cx.simulate_resize(size(px(1000.), px(800.)));

        // 1. Aportar 400_000 desde Banco hacia Fondo S&P 500.
        let store_aporte = store.clone();
        let form_aporte = cx.update(|window, cx| {
            let form = cx.new(|cx| InversionForm::new(store_aporte, Some(fondo_id), window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.modo, ModoInversion::Aportar);
                assert_eq!(f.cuentas_liquidas.len(), 1);
                assert_eq!(f.inversion_id, Some(fondo_id));
                assert_eq!(f.liquida_id, Some(banco_id));
                f.operacion.establecer_monto("400000".into(), window, cx);
                f.descripcion_input.update(cx, |input, cx| {
                    input.replace_all("Aporte mensual", window, cx);
                });
            });
            abrir_dialog_formulario(
                "Operación de inversión",
                ANCHO_FORMULARIO,
                "Registrar operación",
                form.clone(),
                window,
                cx,
            );
            form
        });
        dibujar(cx);
        pulsar(cx, "dialog-form-guardar");
        drop(form_aporte);

        store.read_with(cx, |s, _| {
            assert_eq!(s.cuenta(banco_id).unwrap().saldo, 600_000);
            assert_eq!(s.cuenta(fondo_id).unwrap().saldo, 400_000);
            let movs = s.movimientos();
            assert_eq!(movs.len(), 2);
            assert_eq!(movs[0].descripcion, "Inversión en Fondo S&P 500: Aporte mensual");
            assert_eq!(movs[1].descripcion, "Aporte desde Banco: Aporte mensual");
        });

        // 2. Retirar 150_000 desde Fondo S&P 500 hacia Banco usando el toggle "Retirar".
        let store_retiro = store.clone();
        let form_retiro = cx.update(|window, cx| {
            let form = cx.new(|cx| InversionForm::new(store_retiro, Some(fondo_id), window, cx));
            abrir_dialog_formulario(
                "Operación de inversión",
                ANCHO_FORMULARIO,
                "Registrar operación",
                form.clone(),
                window,
                cx,
            );
            form
        });
        dibujar(cx);
        pulsar(cx, "inv-modo-retirar");

        // Primero intentar retirar más del saldo disponible -> error sin modificar saldos.
        cx.update(|window, cx| {
            form_retiro.update(cx, |f, cx| {
                assert_eq!(f.modo, ModoInversion::Retirar);
                f.operacion.establecer_monto("500000".into(), window, cx);
                assert!(f.guardar(cx).is_err());
                f.operacion.establecer_monto("150000".into(), window, cx);
            });
        });
        dibujar(cx);
        pulsar(cx, "dialog-form-guardar");

        store.read_with(cx, |s, _| {
            assert_eq!(s.cuenta(banco_id).unwrap().saldo, 750_000);
            assert_eq!(s.cuenta(fondo_id).unwrap().saldo, 250_000);
            let movs = s.movimientos();
            assert_eq!(movs.len(), 4);
            assert_eq!(movs[2].descripcion, "Retiro hacia Banco");
            assert_eq!(movs[3].descripcion, "Retiro desde Fondo S&P 500");
        });
    }
}
