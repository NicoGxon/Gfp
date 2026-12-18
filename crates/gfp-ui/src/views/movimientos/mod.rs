mod campos;
mod detalle;
mod filtros;
pub(super) mod formulario;
mod tabla;
mod transferencia;

use gfp_dominio::entidades::{CuentaId, Movimiento};
use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::escala::sincronizar_por_ancho_util;
use crate::components::{EmptyState, PageHeader};
use crate::format::formatear_dinero;
use crate::store::{AppStore, AppStoreEvent};

use self::formulario::abrir_dialog_movimiento;
use self::tabla::{ColumnasVisibles, FilaMovimiento, render_tabla_movimientos};
use self::transferencia::abrir_dialog_transferencia;
use super::FiltroMovimientos;

pub struct MovimientosView {
    pub(super) store: Entity<AppStore>,
    pub(super) filtro_cuenta: Option<CuentaId>,
    pub(super) filtro_mes: Option<FiltroMovimientos>,
    columnas: ColumnasVisibles,
    _subscription: Subscription,
}

impl MovimientosView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
            if *event == AppStoreEvent::BaseDatosCambiada {
                this.filtro_mes = None;
                this.filtro_cuenta = None;
            } else {
                let store = store.read(cx);
                if this
                    .filtro_mes
                    .as_ref()
                    .is_some_and(|f| !store.existe_moneda(&f.mes.codigo_moneda))
                {
                    this.filtro_mes = None;
                }
                if this
                    .filtro_cuenta
                    .is_some_and(|id| !store.existe_cuenta(id))
                {
                    this.filtro_cuenta = None;
                }
            }
            cx.notify();
        });
        Self {
            store,
            filtro_cuenta: None,
            filtro_mes: None,
            columnas: ColumnasVisibles::default(),
            _subscription: subscription,
        }
    }

    pub fn abrir_filtrados(&mut self, filtro: &FiltroMovimientos, cx: &mut Context<Self>) {
        self.filtro_cuenta = None;
        self.filtro_mes = Some(filtro.clone());
        cx.notify();
    }

    #[cfg(all(test, debug_assertions))]
    pub(crate) fn establecer_filtro_cuenta_prueba(
        &mut self,
        cuenta_id: Option<CuentaId>,
        cx: &mut Context<Self>,
    ) {
        self.filtro_cuenta = cuenta_id;
        cx.notify();
    }

    #[cfg(all(test, debug_assertions))]
    pub(crate) fn filtro_cuenta_prueba(&self) -> Option<CuentaId> {
        self.filtro_cuenta
    }

    #[cfg(all(test, debug_assertions))]
    pub(crate) fn filtro_mes_prueba(&self) -> Option<&FiltroMovimientos> {
        self.filtro_mes.as_ref()
    }

    fn coincide(&self, m: &Movimiento) -> bool {
        self.filtro_cuenta.is_none_or(|id| m.cuenta_id == id)
            && self
                .filtro_mes
                .as_ref()
                .is_none_or(|filtro| filtro.contiene(m))
    }
}

impl Render for MovimientosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columnas = self.columnas;
        let vista = cx.weak_entity();
        let store = self.store.read(cx);

        let origen = self
            .filtro_mes
            .as_ref()
            .filter(|f| !f.solo_pendientes)
            .map(|f| store.movimientos_del_periodo(f.mes.periodo))
            .unwrap_or_else(|| store.movimientos());

        let formato_num = store.formato_numero();
        let filas: Vec<FilaMovimiento> = origen
            .iter()
            .rev()
            .filter(|m| self.coincide(m))
            .map(|m| {
                let subtitulo_deuda = subtitulo_deuda_movimiento(store, m, formato_num);
                FilaMovimiento {
                    movimiento: m.clone(),
                    fecha: m.fecha.format(store.formato_fecha().patron()).to_string(),
                    descripcion: if m.descripcion.is_empty() {
                        "(Sin descripción)".to_string()
                    } else {
                        m.descripcion.clone()
                    },
                    subtitulo_deuda,
                    cuenta: store.nombre_cuenta(m.cuenta_id),
                    categoria: store.categoria_movimiento(m),
                    monto: formatear_dinero(m.monto.monto, &m.monto.moneda, formato_num),
                }
            })
            .collect();

        let total = filas.len();
        let store_recargar = self.store.clone();
        let store_transferir = self.store.clone();
        let store_nuevo = self.store.clone();

        v_flex()
            .size_full()
            .min_w_0()
            .gap_4()
            // Medir el ancho útil del contenedor, no el viewport completo con barra lateral.
            .on_prepaint(sincronizar_por_ancho_util(
                vista,
                columnas,
                ColumnasVisibles::desde_ancho,
                |this, nuevas| this.columnas = nuevas,
            ))
            .child(
                PageHeader::new("Movimientos")
                    .subtitle(if total == 1 {
                        "1 movimiento".into()
                    } else {
                        format!("{total} movimientos")
                    })
                    .action(
                        Button::new("mov-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_recargar.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("mov-transferir")
                            .outline()
                            .icon(IconName::ArrowLeftRight)
                            .label("Transferir")
                            .when(store.cuentas().len() < 2, |b| {
                                b.disabled(true)
                                    .tooltip("Registra dos cuentas para transferir")
                            })
                            .on_click(move |_, window, cx| {
                                abrir_dialog_transferencia(store_transferir.clone(), window, cx);
                            }),
                    )
                    .action(
                        Button::new("mov-nuevo")
                            .primary()
                            .icon(IconName::Plus)
                            .label("Nuevo movimiento")
                            .when(store.cuentas().is_empty(), |b| {
                                b.disabled(true).tooltip("Crea una cuenta primero")
                            })
                            .on_click(move |_, window, cx| {
                                abrir_dialog_movimiento(store_nuevo.clone(), None, window, cx);
                            }),
                    ),
            )
            .child(filtros::render(self, cx))
            .child(
                if let Some(filtro) = &self.filtro_mes
                    && filas.is_empty()
                {
                    EmptyState::new(if filtro.solo_pendientes {
                        "No hay movimientos pendientes para esta selección."
                    } else {
                        "No hay movimientos para esta selección."
                    })
                    .into_any_element()
                } else {
                    render_tabla_movimientos(self.store.clone(), filas, columnas, cx)
                },
            )
    }
}

fn subtitulo_deuda_movimiento(
    store: &AppStore,
    mov: &Movimiento,
    formato_num: gfp_config::FormatoNumero,
) -> Option<String> {
    if let Some(progreso) = store.progreso_deuda(mov) {
        let avance = match progreso.cuotas_totales {
            Some(total) => format!("Cuotas {}/{}", progreso.cuotas_pagadas, total),
            None if progreso.cuotas_pagadas > 0 => format!(
                "{} {}",
                progreso.cuotas_pagadas,
                if progreso.cuotas_pagadas == 1 {
                    "pago"
                } else {
                    "pagos"
                }
            ),
            None => return None,
        };
        if progreso.saldada() {
            return Some(format!("Saldada · {avance}"));
        }
        let restante = formatear_dinero(progreso.saldo_pendiente, &mov.monto.moneda, formato_num);
        return Some(format!("{avance} · Restan {restante}"));
    }

    if let Some(deuda) = store.deuda_vinculada_de(mov) {
        let etiqueta = if deuda.descripcion.is_empty() {
            format!("deuda #{}", deuda.id)
        } else {
            format!("deuda #{} · {}", deuda.id, deuda.descripcion)
        };
        return Some(format!("Pago de {etiqueta}"));
    }

    None
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_config::{Configuracion, DirectorioApp};
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gpui_kit::{AppContext, TestAppContext, px, size};

    use super::{ColumnasVisibles, MovimientosView};
    use crate::store::AppStore;

    #[gpui_kit::test]
    fn movimientos_respeta_ancho_util_del_contenedor(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let config = Configuracion::cargar(&dir).unwrap();
        let store = AppStore::abrir(dir, config, ":memory:").unwrap();
        let store = cx.new(|_| store);
        store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let cta = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Banco".into(),
                        tipo: TipoCuenta::Banco,
                        moneda: cop.clone(),
                        saldo: 100_000,
                    },
                    cx,
                )
                .unwrap();
            s.registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cta.id,
                    categoria_id: None,
                    fecha: NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
                    monto: Dinero {
                        monto: 25_000,
                        moneda: cop,
                    },
                    transaccion: ClasificacionTransaccion::Gasto,
                    tipo: DireccionFlujo::Salida,
                    descripcion: "Compra supermercado".into(),
                    estado: EstadoTransaccion::Completado,
                    cuotas_totales: None,
                },
                cx,
            )
            .unwrap();
        });

        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| MovimientosView::new(store, cx));

        for (ancho, rem) in [(885., 18.), (1116., 18.), (885., 24.), (540., 18.)] {
            cx.update(|window, cx| {
                window.set_rem_size(px(rem));
                window.simulate_next_frame(cx);
            });
            cx.simulate_resize(size(px(ancho), px(900.)));
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
            let esperado = ColumnasVisibles::desde_ancho(px(ancho), px(rem));
            assert_eq!(vista.read_with(cx, |v, _| v.columnas), esperado);
            let descripcion = cx.debug_bounds("mov-descripcion").unwrap();
            let acciones = cx.debug_bounds("mov-acciones").unwrap();
            assert!(descripcion.size.height < px(2. * rem));
            assert!(acciones.right() <= px(ancho));
        }
    }
}
