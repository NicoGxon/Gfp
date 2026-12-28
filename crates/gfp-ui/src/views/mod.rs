use gfp_dominio::entidades::{DireccionFlujo, Moneda, Movimiento, NaiveDate, PeriodoMensual};
use gpui_kit::assets::IconName;
use gpui_kit::{Context, IntoElement, ParentElement, Styled};

use crate::components::badges::tono_flujo;
use crate::components::form::{segmentos, toggle_semantico};
use crate::format::formatear_periodo;
use crate::store::{AppStore, AppStoreEvent};

pub mod catalogos;
pub mod configuracion;
pub mod cuentas;
pub mod movimientos;
pub mod presupuesto;
pub mod resumen;

pub use catalogos::CatalogosView;
pub use configuracion::abrir_dialog_configuracion;
pub use cuentas::CuentasView;
pub use movimientos::MovimientosView;
pub use presupuesto::PresupuestoView;
pub use resumen::{ResumenEvent, ResumenView};

/// Control segmentado reutilizable para elegir entre Gasto (`Salida`) e Ingreso (`Entrada`).
pub(super) fn selector_flujo<T: 'static>(
    id_prefijo: &'static str,
    actual: &DireccionFlujo,
    elegir: fn(&mut T, DireccionFlujo, &mut Context<T>),
    cx: &Context<T>,
) -> impl IntoElement + use<T> {
    let es_salida = *actual == DireccionFlujo::Salida;
    let es_entrada = *actual == DireccionFlujo::Entrada;

    segmentos(cx)
        .child(
            toggle_semantico(
                (id_prefijo, 0usize),
                "Gasto",
                Some(IconName::ArrowUpRight),
                tono_flujo(&DireccionFlujo::Salida),
                es_salida,
                cx,
                cx.listener(move |this, _, _, cx| elegir(this, DireccionFlujo::Salida, cx)),
            )
            .flex_1(),
        )
        .child(
            toggle_semantico(
                (id_prefijo, 1usize),
                "Ingreso",
                Some(IconName::ArrowDownLeft),
                tono_flujo(&DireccionFlujo::Entrada),
                es_entrada,
                cx,
                cx.listener(move |this, _, _, cx| elegir(this, DireccionFlujo::Entrada, cx)),
            )
            .flex_1(),
        )
}

/// Selección editable de una vista mensual (período y moneda opcional).
/// Se separa de `FiltroMensual`, que siempre transporta una moneda ya resuelta y válida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SeleccionMensual {
    pub(super) periodo: PeriodoMensual,
    pub(super) moneda_codigo: Option<String>,
}

impl SeleccionMensual {
    pub(super) fn actual(hoy: NaiveDate) -> Self {
        Self {
            periodo: PeriodoMensual::desde_fecha(hoy),
            moneda_codigo: None,
        }
    }

    pub(super) fn sincronizar(&mut self, store: &AppStore, event: AppStoreEvent, hoy: NaiveDate) {
        if event == AppStoreEvent::BaseDatosCambiada {
            *self = Self::actual(hoy);
        } else if self
            .moneda_codigo
            .as_deref()
            .is_some_and(|codigo| !store.existe_moneda(codigo))
        {
            self.moneda_codigo = None;
        }
    }

    pub(super) fn aplicar_filtro(&mut self, filtro: &FiltroMensual) {
        self.periodo = filtro.periodo;
        self.moneda_codigo = Some(filtro.codigo_moneda.clone());
    }

    pub(super) fn resolver<'a>(&self, store: &'a AppStore) -> Option<(&'a Moneda, FiltroMensual)> {
        let moneda = store.moneda_activa(self.moneda_codigo.as_deref())?;
        let filtro = FiltroMensual {
            periodo: self.periodo,
            codigo_moneda: moneda.codigo.clone(),
        };
        Some((moneda, filtro))
    }
}

/// Período y moneda ya resueltos que identifican el contexto al navegar entre vistas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiltroMensual {
    pub periodo: PeriodoMensual,
    pub codigo_moneda: String,
}

impl FiltroMensual {
    fn etiqueta(&self) -> String {
        format!(
            "{} · {}",
            formatear_periodo(self.periodo),
            self.codigo_moneda
        )
    }

    fn contiene(&self, movimiento: &Movimiento) -> bool {
        self.periodo.contiene_fecha(movimiento.fecha)
            && self.codigo_moneda == movimiento.monto.moneda.codigo
    }
}

/// Filtro de navegación hacia Movimientos:
/// - `solo_pendientes = false`: todos los movimientos del mes y moneda (incluidas transferencias y todos los estados).
/// - `solo_pendientes = true`: solo ingresos y gastos pendientes del mes y moneda (excluye transferencias).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiltroMovimientos {
    pub mes: FiltroMensual,
    pub solo_pendientes: bool,
}

impl FiltroMovimientos {
    fn contiene(&self, movimiento: &Movimiento) -> bool {
        if self.solo_pendientes {
            movimiento.monto.moneda.codigo == self.mes.codigo_moneda
                && movimiento.vigente_como_pendiente_en(self.mes.periodo)
        } else {
            self.mes.contiene(movimiento)
        }
    }
}

#[cfg(test)]
mod tests {
    use gfp_config::Configuracion;
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo, EstadoTransaccion, Moneda,
        Movimiento, MovimientoId, NaiveDate, PeriodoMensual,
    };
    use gpui_kit::TestAppContext;

    use super::{FiltroMensual, FiltroMovimientos, SeleccionMensual};
    use crate::store::AppStoreEvent;
    use crate::test_support::abrir_store_en_memoria_con_config;

    #[gpui_kit::test]
    fn seleccion_mensual_resuelve_sincroniza_y_reinicia_en_cambio_de_base(
        cx: &mut TestAppContext,
    ) {
        let mut config = Configuracion::default();
        config.formato.moneda_predeterminada = Some("COP".into());
        let (_tmp, store) = abrir_store_en_memoria_con_config(config, cx);

        let hoy = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        let otro_mes = PeriodoMensual::nuevo(2025, 11).unwrap();

        // Sin monedas -> estado vacío
        let mut sel = SeleccionMensual::actual(hoy);
        store.read_with(cx, |s, _| {
            assert!(sel.resolver(s).is_none());
        });

        store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
            s.crear_moneda("EUR".into(), 2, cx).unwrap();
        });

        // Sin selección manual usa la preferencia (COP)
        store.read_with(cx, |s, _| {
            let (m, filtro) = sel.resolver(s).unwrap();
            assert_eq!(m.codigo, "COP");
            assert_eq!(filtro.codigo_moneda, "COP");
        });

        // Selección manual (EUR) y otro mes se conservan ante actualizaciones normales
        sel.periodo = otro_mes;
        sel.moneda_codigo = Some("EUR".into());
        store.read_with(cx, |s, _| {
            sel.sincronizar(s, AppStoreEvent::Actualizado, hoy);
            let (m, filtro) = sel.resolver(s).unwrap();
            assert_eq!(m.codigo, "EUR");
            assert_eq!(filtro.periodo, otro_mes);
        });

        // Eliminar EUR descarta solo la moneda obsoleta y conserva el período
        store.update(cx, |s, cx| {
            s.eliminar_moneda("EUR", cx).unwrap();
        });
        store.read_with(cx, |s, _| {
            sel.sincronizar(s, AppStoreEvent::Actualizado, hoy);
            assert_eq!(sel.moneda_codigo, None);
            assert_eq!(sel.periodo, otro_mes);
            let (m, _) = sel.resolver(s).unwrap();
            assert_eq!(m.codigo, "COP");
        });

        // BaseDatosCambiada reinicia período al actual y limpia la selección manual
        sel.moneda_codigo = Some("USD".into());
        store.read_with(cx, |s, _| {
            sel.sincronizar(s, AppStoreEvent::BaseDatosCambiada, hoy);
            assert_eq!(sel.periodo, PeriodoMensual::desde_fecha(hoy));
            assert_eq!(sel.moneda_codigo, None);
        });
    }

    #[test]
    fn filtro_movimientos_distingue_todos_de_pendientes_sin_transferencias() {
        let cop = Moneda {
            codigo: "COP".into(),
            decimales: 0,
        };
        let fecha = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        let mes = FiltroMensual {
            periodo: PeriodoMensual::nuevo(2026, 3).unwrap(),
            codigo_moneda: "COP".into(),
        };
        let mov = |transaccion, estado| Movimiento {
            id: MovimientoId(1),
            fecha,
            monto: Dinero {
                monto: 100,
                moneda: cop.clone(),
            },
            cuenta_id: CuentaId(1),
            categoria_id: None,
            transaccion,
            tipo: DireccionFlujo::Salida,
            descripcion: String::new(),
            estado,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales: None,
        };

        let gasto_ok = mov(ClasificacionTransaccion::Gasto, EstadoTransaccion::Completado);
        let gasto_pend = mov(ClasificacionTransaccion::Gasto, EstadoTransaccion::Pendiente);
        let transf_pend = mov(
            ClasificacionTransaccion::Transferencia,
            EstadoTransaccion::Pendiente,
        );

        let todos = FiltroMovimientos {
            mes: mes.clone(),
            solo_pendientes: false,
        };
        assert!(todos.contiene(&gasto_ok));
        assert!(todos.contiene(&gasto_pend));
        assert!(todos.contiene(&transf_pend));

        let pendientes = FiltroMovimientos {
            mes,
            solo_pendientes: true,
        };
        assert!(!pendientes.contiene(&gasto_ok));
        assert!(pendientes.contiene(&gasto_pend));
        assert!(!pendientes.contiene(&transf_pend));
    }
}
