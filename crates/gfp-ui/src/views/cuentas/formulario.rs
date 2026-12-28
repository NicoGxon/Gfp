use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, NuevaCuenta, TipoCuenta};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::InputOpticoExt;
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

    fn render_campos_creacion(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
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
                Input::new(&self.saldo_input)
                    .text_right()
                    .centrado_optico(window, cx),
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let detalle = if self.editar_id.is_some() {
            self.render_nota_edicion(cx)
        } else {
            Some(self.render_campos_creacion(window, cx))
        };

        v_flex()
            .gap_3()
            .child(form_field(
                "Nombre",
                Input::new(&self.nombre_input).centrado_optico(window, cx),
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
