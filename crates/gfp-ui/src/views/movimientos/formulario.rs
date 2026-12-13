use chrono::Local;
use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, Dinero, DireccionFlujo,
    EstadoTransaccion, Movimiento, MovimientoId, NaiveDate,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    FormularioDialog, abrir_dialog_confirmar, abrir_dialog_formulario,
};
use crate::components::form::{error_banner, form_field, toggle_button};
use crate::format::{formatear_dinero, formatear_monto_editable, parsear_monto};
use crate::store::AppStore;

pub struct MovimientoForm {
    store: Entity<AppStore>,
    editar_id: Option<MovimientoId>,
    es_transferencia: bool,
    cuentas: Vec<Cuenta>,
    categorias: Vec<Categoria>,
    cuenta_idx: usize,
    tipo: DireccionFlujo,
    categoria_id: Option<CategoriaId>,
    estado: EstadoTransaccion,
    fecha_input: Entity<InputState>,
    monto_input: Entity<InputState>,
    descripcion_input: Entity<InputState>,
    error: Option<String>,
}

impl MovimientoForm {
    pub fn new(
        store: Entity<AppStore>,
        inicial: Option<&Movimiento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (cuentas, categorias) = {
            let s = store.read(cx);
            (s.cuentas().to_vec(), s.categorias().to_vec())
        };

        let editar_id = inicial.map(|m| m.id);
        let es_transferencia =
            inicial.is_some_and(|m| m.transaccion == ClasificacionTransaccion::Transferencia);
        let cuenta_idx = inicial
            .and_then(|m| cuentas.iter().position(|c| c.id == m.cuenta_id))
            .unwrap_or(0);
        let tipo = inicial
            .map(|m| m.tipo.clone())
            .unwrap_or(DireccionFlujo::Salida);
        let categoria_id = inicial.and_then(|m| m.categoria_id);
        let estado = inicial
            .map(|m| m.estado.clone())
            .unwrap_or(EstadoTransaccion::Completado);

        let fecha_inicial = inicial
            .map(|m| m.fecha.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| Local::now().date_naive().format("%Y-%m-%d").to_string());

        let monto_inicial = inicial
            .map(|m| {
                formatear_monto_editable(
                    m.monto.monto,
                    m.monto.moneda.decimales,
                    store.read(cx).formato_numero(),
                )
            })
            .unwrap_or_default();

        let descripcion_inicial = inicial.map(|m| m.descripcion.clone()).unwrap_or_default();

        let fecha_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("YYYY-MM-DD")
                .default_value(fecha_inicial)
        });

        let monto_input = crate::components::money_input::campo_monto(
            monto_inicial,
            store.read(cx).formato_numero(),
            window,
            cx,
        );

        let descripcion_input = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx).placeholder("Ej. Mercado semanal, Pago de nómina...");
            if !descripcion_inicial.is_empty() {
                state = state.default_value(descripcion_inicial);
            }
            state
        });

        Self {
            store,
            editar_id,
            es_transferencia,
            cuentas,
            categorias,
            cuenta_idx,
            tipo,
            categoria_id,
            estado,
            fecha_input,
            monto_input,
            descripcion_input,
            error: None,
        }
    }

    fn cambiar_tipo(&mut self, nuevo: DireccionFlujo, cx: &mut Context<Self>) {
        if self.tipo != nuevo {
            self.tipo = nuevo;
            self.categoria_id = None;
            cx.notify();
        }
    }

    fn render_selector_flujo(&self, cx: &Context<Self>) -> impl IntoElement {
        let es_entrada = self.tipo == DireccionFlujo::Entrada;
        let es_salida = self.tipo == DireccionFlujo::Salida;

        h_flex()
            .gap_2()
            .child(
                toggle_button(
                    "mov-tipo-gasto",
                    "Gasto (Salida)",
                    Some(IconName::ArrowUpRight),
                    es_salida,
                    cx.listener(|this, _, _, cx| this.cambiar_tipo(DireccionFlujo::Salida, cx)),
                )
                .flex_1(),
            )
            .child(
                toggle_button(
                    "mov-tipo-ingreso",
                    "Ingreso (Entrada)",
                    Some(IconName::ArrowDownLeft),
                    es_entrada,
                    cx.listener(|this, _, _, cx| this.cambiar_tipo(DireccionFlujo::Entrada, cx)),
                )
                .flex_1(),
            )
    }

    fn render_selector_cuenta(&self, cx: &Context<Self>) -> AnyElement {
        if self.cuentas.is_empty() {
            return error_banner(
                "No hay cuentas registradas. Crea una primero en Cuentas.",
                cx,
            )
            .into_any_element();
        }

        let cuenta_idx = self.cuenta_idx;
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(self.cuentas.iter().enumerate().map(|(idx, cuenta)| {
                toggle_button(
                    ("mov-cta", idx),
                    format!("{} ({})", cuenta.nombre, cuenta.moneda.codigo),
                    None,
                    idx == cuenta_idx,
                    cx.listener(move |this, _, _, cx| {
                        this.cuenta_idx = idx;
                        cx.notify();
                    }),
                )
            }))
            .into_any_element()
    }

    fn render_selector_categoria(&self, cx: &Context<Self>) -> impl IntoElement {
        let cat_sel = self.categoria_id;
        let compatibles: Vec<_> = self
            .categorias
            .iter()
            .filter(|c| c.tipo == self.tipo)
            .cloned()
            .collect();

        h_flex()
            .flex_wrap()
            .gap_2()
            .child(toggle_button(
                "mov-cat-ninguna",
                "Sin categoría",
                None,
                cat_sel.is_none(),
                cx.listener(|this, _, _, cx| {
                    this.categoria_id = None;
                    cx.notify();
                }),
            ))
            .children(compatibles.into_iter().map(|cat| {
                let id = cat.id;
                toggle_button(
                    ("mov-cat", id.0 as usize),
                    cat.nombre,
                    None,
                    cat_sel == Some(id),
                    cx.listener(move |this, _, _, cx| {
                        this.categoria_id = Some(id);
                        cx.notify();
                    }),
                )
            }))
    }

    fn render_selector_estado(&self, cx: &Context<Self>) -> impl IntoElement {
        let completado = self.estado == EstadoTransaccion::Completado;
        let pendiente = self.estado == EstadoTransaccion::Pendiente;

        h_flex()
            .gap_2()
            .child(
                toggle_button(
                    "mov-est-completado",
                    "Completado",
                    None,
                    completado,
                    cx.listener(|this, _, _, cx| {
                        this.estado = EstadoTransaccion::Completado;
                        cx.notify();
                    }),
                )
                .flex_1(),
            )
            .child(
                toggle_button(
                    "mov-est-pendiente",
                    "Pendiente",
                    None,
                    pendiente,
                    cx.listener(|this, _, _, cx| {
                        this.estado = EstadoTransaccion::Pendiente;
                        cx.notify();
                    }),
                )
                .flex_1(),
            )
    }
}

impl FormularioDialog for MovimientoForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let Some(cuenta) = self.cuentas.get(self.cuenta_idx).cloned() else {
            return Err("Primero debes crear al menos una cuenta.".to_string());
        };

        let fecha_str = self.fecha_input.read(cx).value().trim().to_string();
        let fecha = NaiveDate::parse_from_str(&fecha_str, "%Y-%m-%d")
            .map_err(|_| "Fecha inválida. Usa el formato YYYY-MM-DD.".to_string())?;

        let monto_str = self.monto_input.read(cx).value();
        let monto = parsear_monto(
            &monto_str,
            cuenta.moneda.decimales,
            false,
            self.store.read(cx).formato_numero(),
        )
        .map_err(|msg| format!("Monto inválido: {}", msg))?;
        if monto <= 0 {
            return Err("El monto debe ser mayor que cero.".to_string());
        }

        let descripcion = self.descripcion_input.read(cx).value().trim().to_string();
        let tipo = self.tipo.clone();
        let transaccion = if self.es_transferencia {
            ClasificacionTransaccion::Transferencia
        } else {
            match tipo {
                DireccionFlujo::Entrada => ClasificacionTransaccion::Ingreso,
                DireccionFlujo::Salida => ClasificacionTransaccion::Gasto,
            }
        };

        let solicitud = SolicitudMovimiento {
            cuenta_id: cuenta.id,
            categoria_id: self.categoria_id,
            fecha,
            monto: Dinero {
                monto,
                moneda: cuenta.moneda.clone(),
            },
            transaccion,
            tipo,
            descripcion,
            estado: self.estado.clone(),
        };

        let editar_id = self.editar_id;
        let resultado = self.store.update(cx, |s, cx| match editar_id {
            Some(id) => s.actualizar_movimiento(id, solicitud, cx),
            None => s.registrar_movimiento(solicitud, cx),
        });

        resultado
            .map(|m| {
                let monto_fmt = formatear_dinero(
                    m.monto.monto,
                    &m.monto.moneda,
                    self.store.read(cx).formato_numero(),
                );
                if editar_id.is_some() {
                    format!("Movimiento #{} actualizado ({}).", m.id, monto_fmt)
                } else {
                    format!("Movimiento registrado ({}).", monto_fmt)
                }
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for MovimientoForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let etiqueta_monto = match self.cuentas.get(self.cuenta_idx) {
            Some(c) => format!("Monto ({})", c.moneda.codigo),
            None => "Monto".to_string(),
        };

        v_flex()
            .gap_4()
            .py_2()
            .child(form_field("Tipo", self.render_selector_flujo(cx), cx))
            .child(form_field("Cuenta", self.render_selector_cuenta(cx), cx))
            .child(form_field(
                "Categoría (opcional)",
                self.render_selector_categoria(cx),
                cx,
            ))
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
            .child(form_field("Estado", self.render_selector_estado(cx), cx))
            .child(form_field(
                "Descripción",
                Input::new(&self.descripcion_input),
                cx,
            ))
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

pub fn abrir_dialog_movimiento(
    store: Entity<AppStore>,
    editar: Option<Movimiento>,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = if editar.is_some() {
        "Editar movimiento"
    } else {
        "Nuevo movimiento"
    };
    let form = cx.new(|cx| MovimientoForm::new(store, editar.as_ref(), window, cx));
    abrir_dialog_formulario(
        titulo,
        px(520.),
        if editar.is_some() {
            "Guardar cambios"
        } else {
            "Registrar movimiento"
        },
        form,
        window,
        cx,
    );
}

pub fn abrir_dialog_eliminar_movimiento(
    store: Entity<AppStore>,
    movimiento: Movimiento,
    window: &mut Window,
    cx: &mut App,
) {
    let id = movimiento.id;
    let asociado_id = movimiento.movimiento_asociado_id;
    let monto_fmt = formatear_dinero(
        movimiento.monto.monto,
        &movimiento.monto.moneda,
        store.read(cx).formato_numero(),
    );
    let mensaje = match asociado_id {
        Some(asoc_id) => format!(
            "¿Seguro que deseas eliminar el movimiento #{} ({})? También se eliminará el movimiento asociado #{} y se revertirán automáticamente los saldos de ambas cuentas.",
            id, monto_fmt, asoc_id
        ),
        None => format!(
            "¿Seguro que deseas eliminar el movimiento #{} ({})? Si estaba completado, el saldo de la cuenta se revertirá automáticamente.",
            id, monto_fmt
        ),
    };

    abrir_dialog_confirmar(
        "Eliminar movimiento",
        mensaje,
        "Eliminar",
        move |_window, cx| {
            store
                .update(cx, |s, cx| s.eliminar_movimiento(id, cx))
                .map(|_| match asociado_id {
                    Some(asoc_id) => format!("Movimientos #{} y #{} eliminados.", id, asoc_id),
                    None => format!("Movimiento #{} eliminado.", id),
                })
                .map_err(|err| err.to_string())
        },
        window,
        cx,
    );
}
