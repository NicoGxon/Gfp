use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, NuevaCuenta, TipoCuenta};
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::Entrada;
use crate::components::badges::icono_tipo_cuenta;
use crate::components::dialogs::{
    ALTO_FORMULARIO, ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_confirmar,
    abrir_dialog_formulario,
};
use crate::components::form::{desplegable, error_banner, fila_campos, form_field, toggle_button};
use crate::format::{etiqueta_tipo_cuenta, formatear_dinero, parsear_monto};
use crate::store::AppStore;

const TIPOS_CUENTA: [TipoCuenta; 4] = [
    TipoCuenta::Efectivo,
    TipoCuenta::Banco,
    TipoCuenta::TarjetaCredito,
    TipoCuenta::Inversion,
];

pub struct CuentaForm {
    store: Entity<AppStore>,
    editar_id: Option<CuentaId>,
    nombre_input: Entity<InputState>,
    saldo_input: Entity<InputState>,
    tipo: TipoCuenta,
    monedas: Vec<Moneda>,
    moneda_idx: usize,
    resumen_edicion: Option<String>,
    error: Option<String>,
}

impl CuentaForm {
    pub fn new(
        store: Entity<AppStore>,
        inicial: Option<&Cuenta>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let monedas = store.read(cx).monedas().to_vec();
        let preferida = store
            .read(cx)
            .configuracion()
            .formato
            .moneda_predeterminada
            .as_deref();
        let moneda_idx = monedas
            .iter()
            .position(|m| Some(m.codigo.as_str()) == preferida)
            .unwrap_or(0);
        let editar_id = inicial.map(|c| c.id);
        let nombre_inicial = inicial.map(|c| c.nombre.clone()).unwrap_or_default();
        let tipo = inicial.map(|c| c.tipo).unwrap_or(TipoCuenta::Banco);
        let resumen_edicion = inicial.map(|c| {
            format!(
                "Moneda: {} · Saldo actual: {} (el saldo solo cambia mediante movimientos o transferencias)",
                c.moneda.codigo,
                formatear_dinero(c.saldo, &c.moneda, store.read(cx).formato_numero())
            )
        });

        let nombre_input = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx).placeholder("Ej. Cuenta Ahorros, Billetera, Visa");
            if !nombre_inicial.is_empty() {
                state = state.default_value(nombre_inicial);
            }
            state
        });

        let saldo_input = crate::components::money_input::campo_monto(
            "0".into(),
            store.read(cx).formato_numero(),
            window,
            cx,
        );

        Self {
            store,
            editar_id,
            nombre_input,
            saldo_input,
            tipo,
            monedas,
            moneda_idx,
            resumen_edicion,
            error: None,
        }
    }

    fn render_selector_tipo(&self, cx: &Context<Self>) -> impl IntoElement {
        let tipo_actual = self.tipo;

        h_flex()
            .flex_wrap()
            .gap_2()
            .children(TIPOS_CUENTA.into_iter().enumerate().map(|(idx, tipo)| {
                let seleccionado = tipo_actual == tipo;
                toggle_button(
                    ("cta-tipo", idx),
                    etiqueta_tipo_cuenta(&tipo),
                    Some(icono_tipo_cuenta(&tipo)),
                    seleccionado,
                    cx.listener(move |this, _, _, cx| {
                        this.tipo = tipo;
                        cx.notify();
                    }),
                )
            }))
    }

    fn render_campos_creacion(&self, cx: &Context<Self>) -> AnyElement {
        let selector_moneda = if self.monedas.is_empty() {
            error_banner(
                "No hay monedas registradas. Crea una primero en Catálogos.",
                cx,
            )
            .into_any_element()
        } else {
            let opciones = self
                .monedas
                .iter()
                .enumerate()
                .map(|(idx, m)| (idx, m.codigo.clone()))
                .collect();
            desplegable(
                "cta-moneda",
                opciones,
                self.moneda_idx,
                |this, idx| this.moneda_idx = idx,
                cx,
            )
            .into_any_element()
        };

        let etiqueta_saldo = match self.monedas.get(self.moneda_idx) {
            Some(m) => format!("Saldo inicial ({})", m.codigo),
            None => "Saldo inicial".to_string(),
        };

        fila_campos(
            form_field("Moneda", selector_moneda, cx),
            form_field(
                etiqueta_saldo,
                Entrada::new(&self.saldo_input).text_right(),
                cx,
            ),
        )
        .into_any_element()
    }

    fn render_nota_edicion(&self, cx: &App) -> Option<AnyElement> {
        let theme = cx.theme();
        self.resumen_edicion.clone().map(|texto| {
            div()
                .p_3()
                .rounded(theme.radius)
                .bg(theme.secondary)
                .border_1()
                .border_color(theme.border)
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(texto)
                .into_any_element()
        })
    }
}

impl FormularioDialog for CuentaForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let nombre = self.nombre_input.read(cx).value().trim().to_string();
        if nombre.is_empty() {
            return Err("El nombre de la cuenta es obligatorio.".to_string());
        }

        let tipo = self.tipo;

        if let Some(id) = self.editar_id {
            return self
                .store
                .update(cx, |s, cx| s.actualizar_cuenta(id, nombre, tipo, cx))
                .map(|c| format!("Cuenta '{}' actualizada.", c.nombre))
                .map_err(|err| err.to_string());
        }

        let Some(moneda) = self.monedas.get(self.moneda_idx).cloned() else {
            return Err(
                "Primero debes crear al menos una moneda en la sección Catálogos.".to_string(),
            );
        };

        let saldo_texto = self.saldo_input.read(cx).value();
        let saldo = parsear_monto(
            &saldo_texto,
            moneda.decimales,
            true,
            self.store.read(cx).formato_numero(),
        )
        .map_err(|msg| format!("Saldo inicial inválido: {}", msg))?;

        self.store
            .update(cx, |s, cx| {
                s.crear_cuenta(
                    NuevaCuenta {
                        nombre,
                        tipo,
                        moneda,
                        saldo,
                    },
                    cx,
                )
            })
            .map(|c| format!("Cuenta '{}' creada.", c.nombre))
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for CuentaForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let detalle = if self.editar_id.is_some() {
            self.render_nota_edicion(cx)
        } else {
            Some(self.render_campos_creacion(cx))
        };

        v_flex()
            .gap_3()
            .child(form_field(
                "Nombre",
                Entrada::new(&self.nombre_input),
                cx,
            ))
            .child(form_field(
                "Tipo de cuenta",
                self.render_selector_tipo(cx),
                cx,
            ))
            .when_some(detalle, |el, seccion| el.child(seccion))
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

pub fn abrir_dialog_cuenta(
    store: Entity<AppStore>,
    editar: Option<Cuenta>,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = if editar.is_some() {
        "Editar cuenta"
    } else {
        "Nueva cuenta"
    };
    let accion = if editar.is_some() {
        "Guardar cambios"
    } else {
        "Crear cuenta"
    };
    abrir_dialog_formulario(
        titulo,
        ANCHO_FORMULARIO,
        ALTO_FORMULARIO,
        accion,
        move |window, cx| cx.new(|cx| CuentaForm::new(store, editar.as_ref(), window, cx)),
        window,
        cx,
    );
}

pub fn abrir_dialog_eliminar_cuenta(
    store: Entity<AppStore>,
    cuenta: Cuenta,
    window: &mut Window,
    cx: &mut App,
) {
    let id = cuenta.id;
    let nombre = cuenta.nombre;
    let mensaje = format!(
        "¿Seguro que deseas eliminar la cuenta '{}'? Solo se puede eliminar si no tiene movimientos asociados.",
        nombre
    );

    abrir_dialog_confirmar(
        "Eliminar cuenta",
        mensaje,
        "Eliminar",
        move |cx| {
            store
                .update(cx, |s, cx| s.eliminar_cuenta(id, cx))
                .map(|_| format!("Cuenta '{}' eliminada.", nombre))
                .map_err(|err| err.to_string())
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use gfp_config::{Configuracion, FormatoNumero};
    use gfp_dominio::entidades::TipoCuenta;
    use gpui_kit::{AppContext, TestAppContext};

    use super::CuentaForm;
    use crate::components::dialogs::FormularioDialog;
    use crate::test_support::{
        abrir_store_en_memoria, abrir_store_en_memoria_con_config, abrir_ventana_prueba,
    };

    #[gpui_kit::test]
    fn cuenta_form_valida_campos_y_crea_con_saldo_segun_moneda_y_tipo(cx: &mut TestAppContext) {
        // 1. Sin monedas registradas exige crear una en Catálogos.
        let (_tmp_vacio, store_vacio) = abrir_store_en_memoria(cx);
        let cx_vacio = abrir_ventana_prueba(cx);
        cx_vacio.update(|window, cx| {
            let form = cx.new(|cx| CuentaForm::new(store_vacio.clone(), None, window, cx));
            form.update(cx, |f, cx| {
                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("Efectivo", window, cx));
                assert!(f.guardar(cx).unwrap_err().contains("Catálogos"));
            });
        });

        // 2. Con monedas (COP 0 dec y USD 2 dec preferida) valida nombre, decimales y saldo negativo.
        let mut config = Configuracion::default();
        config.formato.formato_numero = FormatoNumero::ComaDecimal;
        config.formato.moneda_predeterminada = Some("USD".into());
        let (_tmp, store) = abrir_store_en_memoria_con_config(config, cx);
        store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
        });

        let cx = abrir_ventana_prueba(cx);
        cx.update(|window, cx| {
            let form = cx.new(|cx| CuentaForm::new(store.clone(), None, window, cx));
            form.update(cx, |f, cx| {
                // Preselecciona la moneda predeterminada (USD -> índice 1).
                assert_eq!(f.monedas[f.moneda_idx].codigo, "USD");
                assert_eq!(f.tipo, TipoCuenta::Banco);

                // Nombre vacío -> error obligatorio.
                assert!(f.guardar(cx).unwrap_err().contains("nombre"));

                // Saldo no numérico -> error de saldo inicial inválido.
                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("Banco USD", window, cx));
                f.saldo_input
                    .update(cx, |i, cx| i.replace_all("abc", window, cx));
                assert!(f.guardar(cx).unwrap_err().contains("Saldo inicial inválido"));

                // Crear cuenta en USD con decimales (ComaDecimal: "125,50" -> 12_550).
                f.saldo_input
                    .update(cx, |i, cx| i.replace_all("125,50", window, cx));
                assert!(f.guardar(cx).is_ok());

                // Cambiar a COP (0 decimales) rechaza fracción decimal y acepta saldo negativo en tarjeta.
                f.moneda_idx = 0;
                f.tipo = TipoCuenta::TarjetaCredito;
                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("Visa COP", window, cx));
                f.saldo_input
                    .update(cx, |i, cx| i.replace_all("10,50", window, cx));
                assert!(f.guardar(cx).unwrap_err().contains("Saldo inicial inválido"));

                f.saldo_input
                    .update(cx, |i, cx| i.replace_all("-50000", window, cx));
                assert!(f.guardar(cx).is_ok());
            });
        });

        store.read_with(cx, |s, _| {
            assert_eq!(s.cuentas().len(), 2);
            let usd = s.cuentas().iter().find(|c| c.nombre == "Banco USD").unwrap();
            assert_eq!(usd.moneda.codigo, "USD");
            assert_eq!(usd.saldo, 12_550);
            let visa = s.cuentas().iter().find(|c| c.nombre == "Visa COP").unwrap();
            assert_eq!(visa.tipo, TipoCuenta::TarjetaCredito);
            assert_eq!(visa.moneda.codigo, "COP");
            assert_eq!(visa.saldo, -50_000);
        });
    }

    #[gpui_kit::test]
    fn cuenta_form_en_edicion_conserva_moneda_y_actualiza_nombre_y_tipo(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        let original = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_cuenta(
                gfp_dominio::entidades::NuevaCuenta {
                    nombre: "Billetera".into(),
                    tipo: TipoCuenta::Efectivo,
                    moneda: cop,
                    saldo: 75_000,
                },
                cx,
            )
            .unwrap()
        });

        let cx = abrir_ventana_prueba(cx);
        cx.update(|window, cx| {
            let form = cx.new(|cx| CuentaForm::new(store.clone(), Some(&original), window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.editar_id, Some(original.id));
                assert_eq!(f.nombre_input.read(cx).value(), "Billetera");
                assert_eq!(f.tipo, TipoCuenta::Efectivo);
                let resumen = f.resumen_edicion.as_deref().unwrap();
                assert!(resumen.contains("COP"));
                assert!(resumen.contains("75"));

                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("Cuenta Principal", window, cx));
                f.tipo = TipoCuenta::Banco;
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("actualizada"));
            });
        });

        store.read_with(cx, |s, _| {
            let editada = s.cuenta(original.id).unwrap();
            assert_eq!(editada.nombre, "Cuenta Principal");
            assert_eq!(editada.tipo, TipoCuenta::Banco);
            assert_eq!(editada.moneda.codigo, "COP");
            assert_eq!(editada.saldo, 75_000);
        });
    }
}
