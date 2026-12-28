use super::campos::{CamposOperacion, etiqueta_cuenta};
use crate::components::form::{desplegable, fila_campos, segmentos};
use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, Dinero, DireccionFlujo,
    EstadoTransaccion, Movimiento, MovimientoId, TipoCuenta,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    ALTO_FORMULARIO, ANCHO_FORMULARIO, FormularioDialog, abrir_dialog_confirmar,
    abrir_dialog_formulario,
};
use crate::components::form::{error_banner, form_field, toggle_button, toggle_flujo};
use crate::format::{
    fecha_actual, formatear_dinero, formatear_monto_editable, parsear_cuotas_opcional,
};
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
    operacion: CamposOperacion,
    cuotas_input: Entity<InputState>,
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
        let (cuentas, categorias, formato_cfg) = {
            let s = store.read(cx);
            (
                s.cuentas().to_vec(),
                s.categorias().to_vec(),
                s.configuracion().formato.clone(),
            )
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

        let fecha_inicial = inicial.map(|m| m.fecha).unwrap_or_else(fecha_actual);

        let monto_inicial = inicial
            .map(|m| {
                formatear_monto_editable(
                    m.monto.monto,
                    m.monto.moneda.decimales,
                    formato_cfg.formato_numero,
                )
            })
            .unwrap_or_default();

        let descripcion_inicial = inicial.map(|m| m.descripcion.clone()).unwrap_or_default();
        let cuotas_inicial = inicial
            .and_then(|m| m.cuotas_totales)
            .map(|c| c.to_string())
            .unwrap_or_default();

        let operacion = CamposOperacion::new(fecha_inicial, monto_inicial, formato_cfg, window, cx);

        let cuotas_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("Ej. 3, 6, 12 (vacío = libre)");
            if !cuotas_inicial.is_empty() {
                state = state.default_value(cuotas_inicial);
            }
            state
        });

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
            operacion,
            cuotas_input,
            descripcion_input,
            error: None,
        }
    }

    fn admite_cuotas(&self) -> bool {
        !self.es_transferencia
            && self.tipo == DireccionFlujo::Salida
            && self
                .cuentas
                .get(self.cuenta_idx)
                .is_some_and(|c| c.tipo == TipoCuenta::TarjetaCredito)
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

        segmentos(cx)
            .child(
                toggle_flujo(
                    "mov-tipo-gasto",
                    "Gasto",
                    Some(IconName::ArrowUpRight),
                    DireccionFlujo::Salida,
                    es_salida,
                    cx,
                    cx.listener(|this, _, _, cx| this.cambiar_tipo(DireccionFlujo::Salida, cx)),
                )
                .flex_1(),
            )
            .child(
                toggle_flujo(
                    "mov-tipo-ingreso",
                    "Ingreso",
                    Some(IconName::ArrowDownLeft),
                    DireccionFlujo::Entrada,
                    es_entrada,
                    cx,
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

        let opciones = self
            .cuentas
            .iter()
            .enumerate()
            .map(|(idx, cuenta)| (idx, etiqueta_cuenta(cuenta)))
            .collect();
        desplegable(
            "mov-cuenta",
            opciones,
            self.cuenta_idx,
            |this, idx| this.cuenta_idx = idx,
            cx,
        )
        .into_any_element()
    }

    fn render_selector_categoria(&self, cx: &Context<Self>) -> impl IntoElement {
        let opciones = std::iter::once((None, "Sin categoría".into()))
            .chain(
                self.categorias
                    .iter()
                    .filter(|cat| cat.tipo == self.tipo)
                    .map(|cat| (Some(cat.id), cat.nombre.clone())),
            )
            .collect();
        desplegable(
            "mov-categoria",
            opciones,
            self.categoria_id,
            |this, id| this.categoria_id = id,
            cx,
        )
    }

    fn render_campo_cuotas(&self, cx: &Context<Self>) -> impl IntoElement {
        let nota = if self.estado == EstadoTransaccion::Pendiente {
            "La deuda impacta el saldo de la tarjeta y seguirá visible en pendientes durante las cuotas estipuladas."
        } else {
            "Opcional: indica a cuántas cuotas se difirió la compra."
        };
        v_flex()
            .gap_1()
            .child(form_field(
                "Cuotas (opcional)",
                Input::new(&self.cuotas_input),
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(nota),
            )
    }

    fn render_selector_estado(&self, cx: &Context<Self>) -> impl IntoElement {
        let completado = self.estado == EstadoTransaccion::Completado;
        let pendiente = self.estado == EstadoTransaccion::Pendiente;

        segmentos(cx)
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

        let (fecha, monto) = self.operacion.validar(&cuenta.moneda, cx)?;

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

        let cuotas_totales = if self.admite_cuotas() {
            parsear_cuotas_opcional(&self.cuotas_input.read(cx).value()).map_err(str::to_string)?
        } else {
            None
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
            cuotas_totales,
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
        self.error = error.filter(|_| !self.operacion.tiene_errores());
        cx.notify();
    }
}

impl Render for MovimientoForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moneda = self.cuentas.get(self.cuenta_idx).map(|c| &c.moneda);

        v_flex()
            .gap_3()
            .child(fila_campos(
                form_field("Tipo", self.render_selector_flujo(cx), cx),
                form_field("Estado", self.render_selector_estado(cx), cx),
            ))
            .child(fila_campos(
                form_field("Cuenta", self.render_selector_cuenta(cx), cx),
                form_field(
                    "Categoría (opcional)",
                    self.render_selector_categoria(cx),
                    cx,
                ),
            ))
            .child(self.operacion.fila_para_moneda(moneda, cx))
            .when(self.admite_cuotas(), |el| {
                el.child(self.render_campo_cuotas(cx))
            })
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
    let accion = if editar.is_some() {
        "Guardar cambios"
    } else {
        "Registrar movimiento"
    };
    abrir_dialog_formulario(
        titulo,
        ANCHO_FORMULARIO,
        ALTO_FORMULARIO,
        accion,
        move |window, cx| cx.new(|cx| MovimientoForm::new(store, editar.as_ref(), window, cx)),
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
    let (deuda_vinculada, formato_num) = {
        let s = store.read(cx);
        (
            s.deuda_vinculada_de(&movimiento).map(|d| d.id),
            s.formato_numero(),
        )
    };
    let monto_fmt = formatear_dinero(
        movimiento.monto.monto,
        &movimiento.monto.moneda,
        formato_num,
    );
    let mensaje = match (asociado_id, deuda_vinculada) {
        (Some(asoc_id), Some(deuda_id)) => format!(
            "¿Seguro que deseas eliminar el movimiento #{} ({})? También se eliminará el movimiento asociado #{}, se revertirán los saldos de ambas cuentas y se recalculará el estado de la deuda #{}.",
            id, monto_fmt, asoc_id, deuda_id
        ),
        (Some(asoc_id), None) => format!(
            "¿Seguro que deseas eliminar el movimiento #{} ({})? También se eliminará el movimiento asociado #{} y se revertirán automáticamente los saldos de ambas cuentas.",
            id, monto_fmt, asoc_id
        ),
        (None, _) => format!(
            "¿Seguro que deseas eliminar el movimiento #{} ({})? Si afectaba el saldo de la cuenta, se revertirá automáticamente.",
            id, monto_fmt
        ),
    };

    abrir_dialog_confirmar(
        "Eliminar movimiento",
        mensaje,
        "Eliminar",
        move |cx| {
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
