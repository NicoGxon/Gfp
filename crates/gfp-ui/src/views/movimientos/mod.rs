mod campos;
mod detalle;
mod filtros;
pub(super) mod formulario;
pub(super) mod inversion;
mod tabla;
mod transferencia;

use gfp_dominio::entidades::{CuentaId, Movimiento, NaiveDate};
use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::calendar::{CalendarEvent, CalendarState, Date};
use gpui_kit::component::{Disableable, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::escala::sincronizar_por_ancho_util;
use crate::components::{ButtonEtiquetaExt, EmptyState, PageHeader};
use crate::format::{etiqueta_pago_deuda, formatear_dinero, subtitulo_progreso_deuda};
use crate::store::{AppStore, AppStoreEvent};

use self::filtros::{AtajoFecha, FiltroCategorias, FiltroFechas, jiff_a_naive};
use self::formulario::abrir_dialog_movimiento;
use self::inversion::abrir_dialog_inversion;
use self::tabla::{ColumnasVisibles, FilaMovimiento, render_tabla_movimientos};
use self::transferencia::abrir_dialog_transferencia;
use super::FiltroMovimientos;

pub struct MovimientosView {
    store: Entity<AppStore>,
    filtro_cuenta: Option<CuentaId>,
    filtro_categorias: FiltroCategorias,
    filtro_fechas: FiltroFechas,
    filtro_mes: Option<FiltroMovimientos>,
    popover_categorias_abierto: bool,
    popover_fechas_abierto: bool,
    calendario_fechas: Option<Entity<CalendarState>>,
    columnas: ColumnasVisibles,
    _subscription: Subscription,
    _sub_calendario: Option<Subscription>,
}

impl MovimientosView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
            if *event == AppStoreEvent::BaseDatosCambiada {
                this.filtro_mes = None;
                this.filtro_cuenta = None;
                this.filtro_categorias.limpiar();
                this.filtro_fechas.limpiar();
                this.popover_categorias_abierto = false;
                this.popover_fechas_abierto = false;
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
                this.filtro_categorias
                    .retener_existentes(|id| store.existe_categoria(id));
            }
            cx.notify();
        });
        Self {
            store,
            filtro_cuenta: None,
            filtro_categorias: FiltroCategorias::default(),
            filtro_fechas: FiltroFechas::default(),
            filtro_mes: None,
            popover_categorias_abierto: false,
            popover_fechas_abierto: false,
            calendario_fechas: None,
            columnas: ColumnasVisibles::default(),
            _subscription: subscription,
            _sub_calendario: None,
        }
    }

    pub fn abrir_filtrados(&mut self, filtro: &FiltroMovimientos, cx: &mut Context<Self>) {
        self.filtro_cuenta = None;
        self.filtro_categorias.limpiar();
        self.filtro_fechas.limpiar();
        self.popover_categorias_abierto = false;
        self.popover_fechas_abierto = false;
        self.filtro_mes = Some(filtro.clone());
        cx.notify();
    }

    fn tiene_filtros_manuales(&self) -> bool {
        self.filtro_cuenta.is_some()
            || !self.filtro_categorias.esta_vacio()
            || !self.filtro_fechas.esta_vacio()
    }

    fn sincronizar_calendario_fechas(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rango = self.filtro_fechas.como_calendar_date();
        let calendario = match &self.calendario_fechas {
            Some(cal) => cal.clone(),
            None => {
                let cal = cx.new(|cx| CalendarState::new(window, cx));
                let sub = cx.subscribe_in(
                    &cal,
                    window,
                    |this, _, evento: &CalendarEvent, _, cx| {
                        match evento {
                            CalendarEvent::Selected(Date::Range(inicio, fin)) => {
                                let desde = inicio.and_then(jiff_a_naive);
                                let hasta = fin.and_then(jiff_a_naive);
                                this.filtro_fechas.aplicar_rango(desde, hasta);
                                if desde.is_some() && hasta.is_some() {
                                    this.popover_fechas_abierto = false;
                                }
                            }
                            CalendarEvent::Selected(Date::Single(fecha)) => {
                                let dia = fecha.and_then(jiff_a_naive);
                                this.filtro_fechas.aplicar_rango(dia, dia);
                                if dia.is_some() {
                                    this.popover_fechas_abierto = false;
                                }
                            }
                        }
                        cx.notify();
                    },
                );
                self.calendario_fechas = Some(cal.clone());
                self._sub_calendario = Some(sub);
                cal
            }
        };
        calendario.update(cx, |cal, cx| cal.set_date(rango, window, cx));
    }

    fn aplicar_atajo_fecha(
        &mut self,
        atajo: AtajoFecha,
        hoy: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.filtro_fechas.aplicar_atajo(atajo, hoy);
        self.sincronizar_calendario_fechas(window, cx);
        self.popover_fechas_abierto = false;
        cx.notify();
    }

    fn limpiar_filtro_fechas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filtro_fechas.limpiar();
        if let Some(cal) = &self.calendario_fechas {
            cal.update(cx, |cal, cx| {
                cal.set_date(Date::Range(None, None), window, cx)
            });
        }
        cx.notify();
    }

    fn limpiar_filtros_manuales(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.filtro_cuenta = None;
        self.filtro_categorias.limpiar();
        self.limpiar_filtro_fechas(window, cx);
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
            && self.filtro_categorias.coincide(m)
            && self.filtro_fechas.coincide(m.fecha)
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

        let origen = if let Some(filtro) = self.filtro_mes.as_ref().filter(|f| !f.solo_pendientes)
        {
            store.movimientos_del_periodo(filtro.mes.periodo)
        } else if self.filtro_mes.is_none() && !self.filtro_fechas.esta_vacio() {
            store.movimientos_entre_fechas(self.filtro_fechas.desde, self.filtro_fechas.hasta)
        } else {
            store.movimientos()
        };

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
        let hay_filtros_manuales = self.tiene_filtros_manuales();
        let store_recargar = self.store.clone();
        let store_transferir = self.store.clone();
        let store_invertir = self.store.clone();
        let store_nuevo = self.store.clone();
        let puede_transferir = store.puede_transferir();
        let motivo_inversion = store.disponibilidad_inversion().motivo_no_disponible();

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
                            .etiqueta("Recargar")
                            .on_click(move |_, _, cx| {
                                store_recargar.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("mov-transferir")
                            .debug_selector(|| "mov-transferir".into())
                            .outline()
                            .icon(IconName::ArrowLeftRight)
                            .etiqueta("Transferir")
                            .when(!puede_transferir, |b| {
                                b.disabled(true).tooltip(
                                    "Registra dos cuentas operativas (no inversión) para transferir",
                                )
                            })
                            .on_click(move |_, window, cx| {
                                abrir_dialog_transferencia(store_transferir.clone(), window, cx);
                            }),
                    )
                    .action(
                        Button::new("mov-invertir")
                            .debug_selector(|| "mov-invertir".into())
                            .outline()
                            .icon(IconName::TrendingUp)
                            .etiqueta("Invertir")
                            .when_some(motivo_inversion, |b, motivo| {
                                b.disabled(true).tooltip(motivo)
                            })
                            .on_click(move |_, window, cx| {
                                abrir_dialog_inversion(store_invertir.clone(), None, window, cx);
                            }),
                    )
                    .action(
                        Button::new("mov-nuevo")
                            .primary()
                            .icon(IconName::Plus)
                            .etiqueta("Nuevo movimiento")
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
                    render_tabla_movimientos(
                        self.store.clone(),
                        filas,
                        columnas,
                        hay_filtros_manuales,
                        cx,
                    )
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
        return subtitulo_progreso_deuda(&progreso, &mov.monto.moneda, formato_num);
    }

    store.deuda_vinculada_de(mov).map(etiqueta_pago_deuda)
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
    use gpui_kit::component::calendar::{CalendarEvent, Date};
    use gpui_kit::{TestAppContext, px, size};

    use super::filtros::{AtajoFecha, naive_a_jiff};
    use super::{ColumnasVisibles, MovimientosView};
    use crate::test_support::{abrir_store_en_memoria, dibujar, pulsar};

    #[gpui_kit::test]
    fn movimientos_respeta_ancho_util_del_contenedor(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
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
            dibujar(cx);
            let esperado = ColumnasVisibles::desde_ancho(px(ancho), px(rem));
            assert_eq!(vista.read_with(cx, |v, _| v.columnas), esperado);
            let descripcion = cx.debug_bounds("mov-descripcion").unwrap();
            let acciones = cx.debug_bounds("mov-acciones").unwrap();
            let categorias = cx.debug_bounds("filtro-categorias").unwrap();
            let fechas = cx.debug_bounds("filtro-fechas").unwrap();
            assert!(descripcion.size.height < px(2. * rem));
            assert!(acciones.right() <= px(ancho));
            assert!(categorias.right() <= px(ancho));
            assert!(fechas.right() <= px(ancho));
        }
    }

    struct DatosFiltros {
        _tmp: tempfile::TempDir,
        store: gpui_kit::Entity<crate::store::AppStore>,
        hoy: NaiveDate,
        hace_3_dias: NaiveDate,
        cat_transporte: gfp_dominio::entidades::CategoriaId,
        cat_ocio: gfp_dominio::entidades::CategoriaId,
    }

    fn preparar_store_filtros(cx: &mut TestAppContext) -> DatosFiltros {
        let (tmp, store) = abrir_store_en_memoria(cx);
        let hoy = crate::format::fecha_actual();
        let hace_3_dias = hoy - chrono::Days::new(3);
        let hace_45_dias = hoy - chrono::Days::new(45);

        let (cat_comida, cat_transporte, cat_ocio, m1, m2, m3, m4, m5_sal) =
            store.update(cx, |s, cx| {
                let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
                let cta1 = s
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
                let cta2 = s
                    .crear_cuenta(
                        NuevaCuenta {
                            nombre: "Efectivo".into(),
                            tipo: TipoCuenta::Efectivo,
                            moneda: cop.clone(),
                            saldo: 100_000,
                        },
                        cx,
                    )
                    .unwrap();
                let cat_comida = s
                    .crear_categoria("Alimentación".into(), DireccionFlujo::Salida, cx)
                    .unwrap();
                let cat_transporte = s
                    .crear_categoria("Transporte".into(), DireccionFlujo::Salida, cx)
                    .unwrap();
                let cat_ocio = s
                    .crear_categoria("Ocio".into(), DireccionFlujo::Salida, cx)
                    .unwrap();

                let m1 = s
                    .registrar_movimiento(
                        SolicitudMovimiento {
                            cuenta_id: cta1.id,
                            categoria_id: Some(cat_comida.id),
                            fecha: hoy,
                            monto: Dinero {
                                monto: 20_000,
                                moneda: cop.clone(),
                            },
                            transaccion: ClasificacionTransaccion::Gasto,
                            tipo: DireccionFlujo::Salida,
                            descripcion: "Almuerzo".into(),
                            estado: EstadoTransaccion::Completado,
                            cuotas_totales: None,
                        },
                        cx,
                    )
                    .unwrap();
                let m2 = s
                    .registrar_movimiento(
                        SolicitudMovimiento {
                            cuenta_id: cta1.id,
                            categoria_id: Some(cat_transporte.id),
                            fecha: hace_3_dias,
                            monto: Dinero {
                                monto: 10_000,
                                moneda: cop.clone(),
                            },
                            transaccion: ClasificacionTransaccion::Gasto,
                            tipo: DireccionFlujo::Salida,
                            descripcion: "Taxi".into(),
                            estado: EstadoTransaccion::Completado,
                            cuotas_totales: None,
                        },
                        cx,
                    )
                    .unwrap();
                let m3 = s
                    .registrar_movimiento(
                        SolicitudMovimiento {
                            cuenta_id: cta1.id,
                            categoria_id: None,
                            fecha: hace_45_dias,
                            monto: Dinero {
                                monto: 15_000,
                                moneda: cop.clone(),
                            },
                            transaccion: ClasificacionTransaccion::Gasto,
                            tipo: DireccionFlujo::Salida,
                            descripcion: "Varios".into(),
                            estado: EstadoTransaccion::Completado,
                            cuotas_totales: None,
                        },
                        cx,
                    )
                    .unwrap();
                let m4 = s
                    .registrar_movimiento(
                        SolicitudMovimiento {
                            cuenta_id: cta1.id,
                            categoria_id: Some(cat_comida.id),
                            fecha: hace_45_dias,
                            monto: Dinero {
                                monto: 30_000,
                                moneda: cop,
                            },
                            transaccion: ClasificacionTransaccion::Gasto,
                            tipo: DireccionFlujo::Salida,
                            descripcion: "Mercado antiguo".into(),
                            estado: EstadoTransaccion::Completado,
                            cuotas_totales: None,
                        },
                        cx,
                    )
                    .unwrap();
                let (m5_sal, _) = s
                    .transferir(
                        SolicitudTransferencia {
                            origen_id: cta1.id,
                            destino_id: cta2.id,
                            fecha: hoy,
                            monto: 50_000,
                            descripcion: "Retiro".into(),
                            deuda_id: None,
                        },
                        cx,
                    )
                    .unwrap();
                (
                    cat_comida.id,
                    cat_transporte.id,
                    cat_ocio.id,
                    m1.id,
                    m2.id,
                    m3.id,
                    m4.id,
                    m5_sal.id,
                )
            });

        assert_eq!(cat_comida.0, 1);
        assert_eq!(m1.0, 1);
        assert_eq!(m2.0, 2);
        assert_eq!(m3.0, 3);
        assert_eq!(m4.0, 4);
        assert_eq!(m5_sal.0, 5);

        DatosFiltros {
            _tmp: tmp,
            store,
            hoy,
            hace_3_dias,
            cat_transporte,
            cat_ocio,
        }
    }

    #[gpui_kit::test]
    fn filtro_popover_categorias_soporta_multiseleccion_y_transferencias(cx: &mut TestAppContext) {
        let datos = preparar_store_filtros(cx);

        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| MovimientosView::new(datos.store.clone(), cx));
        cx.simulate_resize(size(px(1200.), px(900.)));
        dibujar(cx);

        // Sin filtros: todos visibles y botón "Limpiar filtros" oculto.
        for id in ["mov-row-1", "mov-row-2", "mov-row-3", "mov-row-4", "mov-row-5"] {
            assert!(cx.debug_bounds(id).is_some(), "esperaba visible {id}");
        }
        assert!(cx.debug_bounds("mov-limpiar-filtros").is_none());

        // Abrir popover de categorías y marcar varias a la vez (Alimentación + Sin categoría).
        pulsar(cx, "filtro-categorias");
        pulsar(cx, "filtro-cat-1");
        pulsar(cx, "filtro-cat-sin-categoria");
        assert!(vista.read_with(cx, |v, _| v.popover_categorias_abierto));
        assert!(cx.debug_bounds("mov-row-1").is_some());
        assert!(cx.debug_bounds("mov-row-2").is_none());
        assert!(cx.debug_bounds("mov-row-3").is_some());
        assert!(cx.debug_bounds("mov-row-4").is_some());
        assert!(cx.debug_bounds("mov-row-5").is_none());

        // Añadir también "Entre cuentas".
        pulsar(cx, "filtro-cat-transferencias");
        assert!(cx.debug_bounds("mov-row-5").is_some());

        // Limpiar todos los filtros manuales desde el botón global.
        pulsar(cx, "mov-limpiar-filtros");
        assert!(cx.debug_bounds("mov-limpiar-filtros").is_none());
        assert!(cx.debug_bounds("mov-row-2").is_some());
    }

    #[gpui_kit::test]
    fn filtro_popover_fechas_combina_atajos_y_rango_calendario(cx: &mut TestAppContext) {
        let datos = preparar_store_filtros(cx);

        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| MovimientosView::new(datos.store.clone(), cx));
        cx.simulate_resize(size(px(1200.), px(900.)));
        dibujar(cx);

        // Combinar categoría + atajo de fechas (abrir fechas cierra categorías).
        pulsar(cx, "filtro-categorias");
        pulsar(cx, "filtro-cat-1");
        pulsar(cx, "filtro-cat-transferencias");
        pulsar(cx, "filtro-fechas");
        assert!(vista.read_with(cx, |v, _| !v.popover_categorias_abierto));
        assert!(vista.read_with(cx, |v, _| v.popover_fechas_abierto));
        pulsar(cx, AtajoFecha::Ultimos7Dias.debug_id());
        assert!(vista.read_with(cx, |v, _| !v.popover_fechas_abierto));

        // Combinación AND: Alimentación/Transferencias + últimos 7 días -> m1 y m5.
        assert!(cx.debug_bounds("mov-row-1").is_some());
        assert!(cx.debug_bounds("mov-row-2").is_none());
        assert!(cx.debug_bounds("mov-row-3").is_none());
        assert!(cx.debug_bounds("mov-row-4").is_none());
        assert!(cx.debug_bounds("mov-row-5").is_some());

        // Limpiar y probar selección de rango en el calendario (1er clic deja abierto, 2do cierra).
        pulsar(cx, "mov-limpiar-filtros");
        pulsar(cx, "filtro-fechas");
        let calendario = vista
            .read_with(cx, |v, _| v.calendario_fechas.clone())
            .expect("calendario inicializado al abrir popover");
        let jiff_inicio = naive_a_jiff(datos.hace_3_dias).unwrap();
        let jiff_fin = naive_a_jiff(datos.hoy).unwrap();
        cx.update(|_, cx| {
            calendario.update(cx, |_, cx| {
                cx.emit(CalendarEvent::Selected(Date::Range(
                    Some(jiff_inicio),
                    None,
                )));
            });
        });
        dibujar(cx);
        assert!(vista.read_with(cx, |v, _| v.popover_fechas_abierto));
        assert!(cx.debug_bounds("mov-row-1").is_some());
        assert!(cx.debug_bounds("mov-row-2").is_some());
        assert!(cx.debug_bounds("mov-row-3").is_none());

        cx.update(|_, cx| {
            calendario.update(cx, |_, cx| {
                cx.emit(CalendarEvent::Selected(Date::Range(
                    Some(jiff_inicio),
                    Some(jiff_fin),
                )));
            });
        });
        dibujar(cx);
        assert!(vista.read_with(cx, |v, _| !v.popover_fechas_abierto));
        assert!(cx.debug_bounds("mov-row-2").is_some());
        assert!(cx.debug_bounds("mov-row-4").is_none());
    }

    #[gpui_kit::test]
    fn movimientos_sanea_categoria_eliminada_y_limpia_filtros_al_cambiar_base(
        cx: &mut TestAppContext,
    ) {
        let datos = preparar_store_filtros(cx);

        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| MovimientosView::new(datos.store.clone(), cx));
        cx.simulate_resize(size(px(1200.), px(900.)));

        vista.update(cx, |v, cx| {
            v.filtro_categorias
                .establecer_categoria(datos.cat_ocio, true);
            v.filtro_categorias
                .establecer_categoria(datos.cat_transporte, true);
            v.filtro_fechas
                .aplicar_atajo(AtajoFecha::Ultimos7Dias, datos.hoy);
            cx.notify();
        });
        datos.store.update(cx, |s, cx| {
            s.eliminar_categoria(datos.cat_ocio, cx).unwrap();
        });
        dibujar(cx);
        vista.read_with(cx, |v, _| {
            assert!(!v.filtro_categorias.categorias.contains(&datos.cat_ocio));
            assert!(
                v.filtro_categorias
                    .categorias
                    .contains(&datos.cat_transporte)
            );
        });

        // Cambiar de base limpia los filtros manuales propios de MovimientosView.
        datos.store.update(cx, |s, cx| {
            s.crear_base_datos("nueva", cx).unwrap();
        });
        dibujar(cx);
        vista.read_with(cx, |v, _| {
            assert!(v.filtro_categorias.esta_vacio());
            assert!(v.filtro_fechas.esta_vacio());
        });
    }

    #[gpui_kit::test]
    fn acciones_transferir_e_invertir_respetan_disponibilidad_de_cuentas(cx: &mut TestAppContext) {
        use crate::test_support::abrir_contexto_modal;
        use gpui_kit::AppContext;
        use gpui_kit::component::Root;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let cop = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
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
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Fondo".into(),
                    tipo: TipoCuenta::Inversion,
                    moneda: cop.clone(),
                    saldo: 0,
                },
                cx,
            )
            .unwrap();
            cop
        });

        cx.update(gpui_kit::init);
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|cx| MovimientosView::new(store.clone(), cx));
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1200.), px(900.)));
        dibujar(padre);

        // Con 1 operativa (Visa) + 1 inversión (Fondo): ambos botones están deshabilitados.
        pulsar(padre, "mov-invertir");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);
        pulsar(padre, "mov-transferir");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);

        // Al añadir una cuenta de Banco en COP, tanto Invertir como Transferir se habilitan.
        store.update(padre, |s, cx| {
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop,
                    saldo: 500_000,
                },
                cx,
            )
            .unwrap();
        });
        dibujar(padre);

        pulsar(padre, "mov-invertir");
        let mut modal_inv = abrir_contexto_modal(padre, size(px(520.), px(520.)));
        assert!(modal_inv.debug_bounds("inv-modo-aportar").is_some());
        assert!(modal_inv.debug_bounds("inv-modo-retirar").is_some());
        modal_inv.simulate_keystrokes("escape");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);

        pulsar(padre, "mov-transferir");
        let mut modal_trf = abrir_contexto_modal(padre, size(px(520.), px(520.)));
        assert!(modal_trf.debug_bounds("trf-origen").is_some());
        assert!(modal_trf.debug_bounds("trf-destino").is_some());
        modal_trf.simulate_keystrokes("escape");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);
    }
}
