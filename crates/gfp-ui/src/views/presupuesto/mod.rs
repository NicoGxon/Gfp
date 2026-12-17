mod formulario;
mod tabla;

use gfp_dominio::entidades::{DireccionFlujo, EstadoPartidaPresupuesto, Moneda, PeriodoMensual};
use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::filtros::{selector_moneda, selector_periodo};
use crate::components::form::{error_banner, segmentos, toggle_button};
use crate::components::{EmptyState, PageHeader, StatCard};
use crate::format::{
    fecha_actual, formatear_diferencia_con_signo, formatear_dinero, formatear_periodo,
    mensaje_pendientes_excluidos, periodo_actual, resumen_meta_flujo,
};
use crate::store::{AppStore, AppStoreEvent};

use self::formulario::{abrir_dialog_copiar_mes, abrir_dialog_presupuesto};
use self::tabla::{ColumnasPresupuesto, ContextoTablaPresupuesto, render_seccion_flujo};
use super::{FiltroMensual, SeleccionMensual};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FiltroFlujo {
    Todos,
    Gastos,
    Ingresos,
}

pub struct PresupuestoView {
    store: Entity<AppStore>,
    seleccion: SeleccionMensual,
    filtro_flujo: FiltroFlujo,
    columnas: ColumnasPresupuesto,
    _subscription: Subscription,
}

impl PresupuestoView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
            this.seleccion
                .sincronizar(store.read(cx), *event, fecha_actual());
            if *event == AppStoreEvent::BaseDatosCambiada {
                this.filtro_flujo = FiltroFlujo::Todos;
            }
            cx.notify();
        });

        Self {
            store,
            seleccion: SeleccionMensual::actual(fecha_actual()),
            filtro_flujo: FiltroFlujo::Todos,
            columnas: ColumnasPresupuesto::default(),
            _subscription: subscription,
        }
    }

    pub fn abrir_mes(&mut self, filtro: &FiltroMensual, cx: &mut Context<Self>) {
        self.seleccion.aplicar_filtro(filtro);
        self.filtro_flujo = FiltroFlujo::Todos;
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn seleccion_prueba(&self) -> (PeriodoMensual, Option<&str>) {
        (
            self.seleccion.periodo,
            self.seleccion.moneda_codigo.as_deref(),
        )
    }

    fn render_barra_contexto(
        &self,
        moneda_activa: Option<&Moneda>,
        hoy: PeriodoMensual,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let filtro_moneda = moneda_activa.and_then(|moneda| {
            selector_moneda(
                self.store.read(cx).monedas(),
                moneda,
                |this, codigo| {
                    this.seleccion.moneda_codigo = Some(codigo);
                },
                cx,
            )
        });

        let filtro = div().w(rems(16.5)).max_w_full().child(
            segmentos(cx)
                .child(
                    toggle_button(
                        "pres-filtro-todos",
                        "Todos",
                        None,
                        self.filtro_flujo == FiltroFlujo::Todos,
                        cx.listener(|this, _, _, cx| {
                            this.filtro_flujo = FiltroFlujo::Todos;
                            cx.notify();
                        }),
                    )
                    .flex_1(),
                )
                .child(
                    toggle_button(
                        "pres-filtro-gastos",
                        "Gastos",
                        None,
                        self.filtro_flujo == FiltroFlujo::Gastos,
                        cx.listener(|this, _, _, cx| {
                            this.filtro_flujo = FiltroFlujo::Gastos;
                            cx.notify();
                        }),
                    )
                    .flex_1(),
                )
                .child(
                    toggle_button(
                        "pres-filtro-ingresos",
                        "Ingresos",
                        None,
                        self.filtro_flujo == FiltroFlujo::Ingresos,
                        cx.listener(|this, _, _, cx| {
                            this.filtro_flujo = FiltroFlujo::Ingresos;
                            cx.notify();
                        }),
                    )
                    .flex_1(),
                ),
        );

        h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(selector_periodo(
                self.seleccion.periodo,
                hoy,
                |this, periodo| this.seleccion.periodo = periodo,
                cx,
            ))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .when_some(filtro_moneda, |el, sel| el.child(sel))
                    .child(filtro),
            )
    }
}

impl Render for PresupuestoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columnas = self.columnas;
        let vista = cx.weak_entity();
        let theme = cx.theme();
        let moneda_activa = self
            .seleccion
            .resolver(self.store.read(cx))
            .map(|(m, _)| m.clone());
        let formato = self.store.read(cx).formato_numero();
        let hay_categorias = !self.store.read(cx).categorias().is_empty();
        let hoy = periodo_actual();
        let periodo = self.seleccion.periodo;
        let periodo_anterior = periodo.mes_anterior();
        let hay_mes_anterior = moneda_activa.as_ref().is_some_and(|m| {
            self.store
                .read(cx)
                .tiene_presupuestos_en_periodo(periodo_anterior, &m.codigo)
        });

        let store_recargar = self.store.clone();
        let store_copiar = self.store.clone();
        let store_asignar = self.store.clone();
        let moneda_para_copiar = moneda_activa.as_ref().map(|m| m.codigo.clone());
        let moneda_para_asignar = moneda_activa.clone();

        let header = PageHeader::new("Presupuesto")
            .subtitle(format!(
                "Planificación mensual por categoría · {}",
                formatear_periodo(periodo)
            ))
            .action(
                Button::new("pres-recargar")
                    .outline()
                    .icon(IconName::RefreshCw)
                    .label("Recargar")
                    .on_click(move |_, _, cx| {
                        store_recargar.update(cx, |s, cx| s.recargar(cx));
                    }),
            )
            .when(hay_mes_anterior, |h| {
                let codigo = moneda_para_copiar.clone().unwrap_or_default();
                h.action(
                    Button::new("pres-copiar-mes")
                        .outline()
                        .icon(IconName::Copy)
                        .label("Copiar mes anterior")
                        .on_click(move |_, window, cx| {
                            abrir_dialog_copiar_mes(
                                store_copiar.clone(),
                                periodo_anterior,
                                periodo,
                                codigo.clone(),
                                window,
                                cx,
                            );
                        }),
                )
            })
            .when(hay_categorias && moneda_para_asignar.is_some(), |h| {
                let moneda = moneda_para_asignar.clone().unwrap();
                h.action(
                    Button::new("pres-asignar")
                        .primary()
                        .icon(IconName::Plus)
                        .label("Asignar presupuesto")
                        .on_click(move |_, window, cx| {
                            abrir_dialog_presupuesto(
                                store_asignar.clone(),
                                periodo,
                                moneda.clone(),
                                None,
                                None,
                                window,
                                cx,
                            );
                        }),
                )
            });

        let contenido = if let Some(moneda) = moneda_activa.as_ref() {
            if !hay_categorias {
                EmptyState::new(
                    "Para crear un presupuesto mensual, primero registra tus categorías de ingresos y gastos en Catálogos.",
                )
                .into_any_element()
            } else {
                match self
                    .store
                    .read(cx)
                    .resumen_presupuesto_mensual(periodo, moneda)
                {
                    Err(error) => error_banner(error.to_string(), cx).into_any_element(),
                    Ok(resumen) => {
                        let partidas_gastos: Vec<EstadoPartidaPresupuesto> = resumen
                            .partidas_por_flujo(&DireccionFlujo::Salida)
                            .into_iter()
                            .cloned()
                            .collect();
                        let partidas_ingresos: Vec<EstadoPartidaPresupuesto> = resumen
                            .partidas_por_flujo(&DireccionFlujo::Entrada)
                            .into_iter()
                            .cloned()
                            .collect();

                        let mostrar_gastos = matches!(
                            self.filtro_flujo,
                            FiltroFlujo::Todos | FiltroFlujo::Gastos
                        ) && (!partidas_gastos.is_empty()
                            || resumen.gastos.sin_categoria > 0);
                        let mostrar_ingresos = matches!(
                            self.filtro_flujo,
                            FiltroFlujo::Todos | FiltroFlujo::Ingresos
                        ) && (!partidas_ingresos.is_empty()
                            || resumen.ingresos.sin_categoria > 0);

                        let hint_gastos = resumen_meta_flujo(
                            &resumen.gastos,
                            &DireccionFlujo::Salida,
                            moneda,
                            formato,
                            true,
                        );
                        let hint_ingresos = resumen_meta_flujo(
                            &resumen.ingresos,
                            &DireccionFlujo::Entrada,
                            moneda,
                            formato,
                            true,
                        );
                        let (hint_balance, error_balance) = match resumen.diferencia_balance() {
                            Ok(desviacion) => (
                                format!(
                                    "Proyectado: {} · Desviación: {}",
                                    formatear_dinero(
                                        resumen.balance_presupuestado(),
                                        moneda,
                                        formato
                                    ),
                                    formatear_diferencia_con_signo(desviacion, moneda, formato),
                                ),
                                None,
                            ),
                            Err(error) => (
                                format!(
                                    "Proyectado: {}",
                                    formatear_dinero(
                                        resumen.balance_presupuestado(),
                                        moneda,
                                        formato
                                    ),
                                ),
                                Some(error.to_string()),
                            ),
                        };
                        let aviso_pendientes = mensaje_pendientes_excluidos(
                            resumen.movimientos_pendientes_excluidos,
                            false,
                        );

                        let sin_partidas_visibles = !mostrar_gastos && !mostrar_ingresos;
                        let mensaje_vacio = if hay_mes_anterior {
                            format!(
                                "No hay partidas ni movimientos completados en {} para {}. Usa «Asignar presupuesto» o «Copiar mes anterior».",
                                moneda.codigo,
                                formatear_periodo(periodo)
                            )
                        } else {
                            format!(
                                "No hay partidas ni movimientos completados en {} para {}. Usa «Asignar presupuesto» para definir montos por categoría.",
                                moneda.codigo,
                                formatear_periodo(periodo)
                            )
                        };

                        let ctx_tabla = ContextoTablaPresupuesto {
                            store: self.store.clone(),
                            periodo,
                            moneda,
                            formato,
                            columnas,
                        };

                        v_flex()
                            .w_full()
                            .min_w_0()
                            .gap_6()
                            // Medir el área de contenido, no la ventana con su barra lateral.
                            .on_prepaint(move |bounds, window, _| {
                                let nuevas = ColumnasPresupuesto::desde_ancho(
                                    bounds.size.width,
                                    window.rem_size(),
                                );
                                if nuevas != columnas {
                                    window.on_next_frame(move |_, cx| {
                                        let _ = vista.update(cx, |this, cx| {
                                            this.columnas = nuevas;
                                            cx.notify();
                                        });
                                    });
                                }
                            })
                            .when_some(error_balance, |el, msg| {
                                el.child(error_banner(msg, cx))
                            })
                            .child(
                                v_flex()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_stretch()
                                            .flex_wrap()
                                            .gap_4()
                                            .child(
                                                StatCard::new(
                                                    format!("Gastos reales ({})", moneda.codigo),
                                                    formatear_dinero(
                                                        resumen.gastos.real,
                                                        moneda,
                                                        formato,
                                                    ),
                                                )
                                                .icon(IconName::ArrowUpRight)
                                                .hint(hint_gastos),
                                            )
                                            .child(
                                                StatCard::new(
                                                    format!("Ingresos reales ({})", moneda.codigo),
                                                    formatear_dinero(
                                                        resumen.ingresos.real,
                                                        moneda,
                                                        formato,
                                                    ),
                                                )
                                                .icon(IconName::ArrowDownLeft)
                                                .hint(hint_ingresos),
                                            )
                                            .child(
                                                StatCard::new(
                                                    format!("Balance real ({})", moneda.codigo),
                                                    formatear_dinero(
                                                        resumen.balance_real(),
                                                        moneda,
                                                        formato,
                                                    ),
                                                )
                                                .destacado()
                                                .icon(IconName::Scale)
                                                .hint(hint_balance),
                                            ),
                                    )
                                    .when_some(aviso_pendientes, |el, aviso| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(aviso),
                                        )
                                    }),
                            )
                            .when(sin_partidas_visibles, |el| {
                                el.child(EmptyState::new(mensaje_vacio))
                            })
                            .when(mostrar_gastos, |el| {
                                el.child(render_seccion_flujo(
                                    &ctx_tabla,
                                    "Gastos",
                                    DireccionFlujo::Salida,
                                    partidas_gastos,
                                    &resumen.gastos,
                                    cx,
                                ))
                            })
                            .when(mostrar_ingresos, |el| {
                                el.child(render_seccion_flujo(
                                    &ctx_tabla,
                                    "Ingresos",
                                    DireccionFlujo::Entrada,
                                    partidas_ingresos,
                                    &resumen.ingresos,
                                    cx,
                                ))
                            })
                            .into_any_element()
                    }
                }
            }
        } else {
            EmptyState::new(
                "Para llevar un presupuesto mensual, primero crea al menos una moneda y tus categorías en Catálogos.",
            )
            .into_any_element()
        };

        v_flex()
            .size_full()
            .gap_6()
            .pr_4()
            .overflow_y_scrollbar()
            .child(header)
            .child(self.render_barra_contexto(moneda_activa.as_ref(), hoy, cx))
            .child(contenido)
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{ColumnasPresupuesto, PresupuestoView};
    use crate::format::periodo_actual;
    use crate::store::AppStore;
    use gfp_config::{Configuracion, DirectorioApp};
    use gfp_dominio::entidades::DireccionFlujo;
    use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;
    use gpui_kit::{AppContext, TestAppContext, px, size};

    #[gpui_kit::test]
    fn presupuesto_respeta_ancho_util_y_altura_de_tarjetas(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let config = Configuracion::cargar(&dir).unwrap();
        let store = AppStore::abrir(dir, config, ":memory:").unwrap();
        let store = cx.new(|_| store);
        store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
            let cat = s
                .crear_categoria("Servicios".into(), DireccionFlujo::Salida, cx)
                .unwrap();
            s.definir_presupuesto(
                SolicitudPresupuesto {
                    periodo: periodo_actual(),
                    categoria_id: cat.id,
                    codigo_moneda: "COP".into(),
                    monto: 25_000,
                },
                cx,
            )
            .unwrap();
        });
        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| PresupuestoView::new(store, cx));

        // Ancho de contenido con la barra lateral expandida, contraída y fuente grande.
        for (ancho, rem) in [(885., 18.), (1116., 18.), (885., 24.), (540., 18.)] {
            cx.simulate_resize(size(px(ancho), px(900.)));
            cx.update(|window, cx| {
                window.set_rem_size(px(rem));
                window.refresh();
                window.draw(cx).clear(cx);
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
            let esperado = ColumnasPresupuesto::desde_ancho(px(ancho - rem), px(rem));
            assert_eq!(vista.read_with(cx, |v, _| v.columnas), esperado);
            let categoria = cx.debug_bounds("pres-categoria").unwrap();
            let acciones = cx.debug_bounds("pres-acciones").unwrap();
            assert!(categoria.size.width >= px(8. * rem), "{categoria:?}");
            assert!(categoria.size.height < px(2. * rem));
            assert!(acciones.right() <= px(ancho - rem));
            let gastos = cx.debug_bounds("Gastos reales (COP)").unwrap();
            let balance = cx.debug_bounds("Balance real (COP)").unwrap();
            assert!(balance.right() <= px(ancho - rem));
            if ancho / rem >= 45. {
                assert_eq!(gastos.top(), balance.top());
                assert_eq!(gastos.bottom(), balance.bottom());
            }
        }
    }

    #[gpui_kit::test]
    fn presupuesto_muestra_error_de_desbordamiento_sin_perder_filtros(cx: &mut TestAppContext) {
        use super::FiltroFlujo;
        use crate::views::FiltroMensual;
        use gfp_dominio::entidades::{
            ClasificacionTransaccion, Dinero, EstadoTransaccion, Moneda, NaiveDate, NuevaCuenta,
            PeriodoMensual, TipoCuenta,
        };
        use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;

        let tmp = tempfile::tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let config = Configuracion::cargar(&dir).unwrap();
        let store = AppStore::abrir(dir, config, ":memory:").unwrap();
        let store = cx.new(|_| store);
        let periodo = PeriodoMensual::nuevo(2026, 3).unwrap();
        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        let pres_b = store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
            let cat_a = s
                .crear_categoria("Vivienda".into(), DireccionFlujo::Salida, cx)
                .unwrap();
            let cat_b = s
                .crear_categoria("Comida".into(), DireccionFlujo::Salida, cx)
                .unwrap();
            let cat_ing = s
                .crear_categoria("Salario".into(), DireccionFlujo::Entrada, cx)
                .unwrap();
            let banco = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Banco".into(),
                        tipo: TipoCuenta::Banco,
                        moneda: usd.clone(),
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            s.definir_presupuesto(
                SolicitudPresupuesto {
                    periodo,
                    categoria_id: cat_a.id,
                    codigo_moneda: "USD".into(),
                    monto: i64::MAX,
                },
                cx,
            )
            .unwrap();
            let pres_b = s
                .definir_presupuesto(
                    SolicitudPresupuesto {
                        periodo,
                        categoria_id: cat_b.id,
                        codigo_moneda: "USD".into(),
                        monto: 1,
                    },
                    cx,
                )
                .unwrap();
            s.registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: banco.id,
                    categoria_id: Some(cat_ing.id),
                    fecha: NaiveDate::from_ymd_opt(2026, 3, 5).unwrap(),
                    monto: Dinero {
                        monto: i64::MAX,
                        moneda: usd.clone(),
                    },
                    transaccion: ClasificacionTransaccion::Ingreso,
                    tipo: DireccionFlujo::Entrada,
                    descripcion: "Ingreso máximo".into(),
                    estado: EstadoTransaccion::Completado,
                },
                cx,
            )
            .unwrap();
            pres_b.id
        });

        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| {
            let mut v = PresupuestoView::new(store.clone(), cx);
            v.abrir_mes(
                &FiltroMensual {
                    periodo,
                    codigo_moneda: "USD".into(),
                },
                cx,
            );
            v.filtro_flujo = FiltroFlujo::Gastos;
            v
        });
        cx.simulate_resize(size(px(1000.), px(900.)));
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });

        // Desbordamiento al sumar partidas presupuestadas: muestra error sin ceros falsos ni perder filtros.
        assert!(cx.debug_bounds("error-banner").is_some());
        assert!(cx.debug_bounds("Balance real (USD)").is_none());
        vista.read_with(cx, |v, _| {
            assert_eq!(v.seleccion.periodo, periodo);
            assert_eq!(v.seleccion.moneda_codigo.as_deref(), Some("USD"));
            assert_eq!(v.filtro_flujo, FiltroFlujo::Gastos);
        });

        // Al eliminar la partida extra, el resumen existe pero diferencia_balance desborda:
        // renderiza sin pánico y conserva las tarjetas/filtros con banner de error.
        store.update(cx, |s, cx| {
            s.eliminar_presupuesto(pres_b, cx).unwrap();
        });
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        assert!(cx.debug_bounds("error-banner").is_some());
        assert!(cx.debug_bounds("Balance real (USD)").is_some());
        vista.read_with(cx, |v, _| {
            assert_eq!(v.seleccion.periodo, periodo);
            assert_eq!(v.seleccion.moneda_codigo.as_deref(), Some("USD"));
            assert_eq!(v.filtro_flujo, FiltroFlujo::Gastos);
        });
    }
}
