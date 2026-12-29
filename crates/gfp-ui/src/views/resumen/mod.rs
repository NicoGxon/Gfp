mod graficos;
mod indicadores;
mod pendientes;
mod presupuesto;
mod recientes;

use gfp_dominio::entidades::PeriodoMensual;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::filtros::{selector_moneda, selector_periodo};
use crate::components::form::error_banner;
use crate::components::{ButtonEtiquetaExt, EmptyState, PageHeader};
use crate::format::fecha_actual;
use crate::store::{AppStore, AppStoreEvent};

use super::movimientos::inversion::abrir_dialog_inversion;
use super::{FiltroMensual, FiltroMovimientos, SeleccionMensual};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumenEvent {
    IrAPresupuesto(FiltroMensual),
    IrAMovimientos(FiltroMovimientos),
}

pub struct ResumenView {
    store: Entity<AppStore>,
    seleccion: SeleccionMensual,
    _subscription: Subscription,
}

impl EventEmitter<ResumenEvent> for ResumenView {}

impl ResumenView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
            this.seleccion
                .sincronizar(store.read(cx), *event, fecha_actual());
            cx.notify();
        });
        Self {
            store,
            seleccion: SeleccionMensual::actual(fecha_actual()),
            _subscription: subscription,
        }
    }

    #[cfg(all(test, debug_assertions))]
    pub(crate) fn establecer_seleccion_prueba(
        &mut self,
        periodo: PeriodoMensual,
        moneda_codigo: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.seleccion.periodo = periodo;
        self.seleccion.moneda_codigo = moneda_codigo;
        cx.notify();
    }

    #[cfg(all(test, debug_assertions))]
    pub(crate) fn seleccion_prueba(&self) -> (PeriodoMensual, Option<&str>) {
        (
            self.seleccion.periodo,
            self.seleccion.moneda_codigo.as_deref(),
        )
    }
}

impl Render for ResumenView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let store_nuevo = self.store.clone();
        let store_invertir = self.store.clone();
        let store_ref = self.store.clone();
        let disponibilidad_inv = store.disponibilidad_inversion();

        let pagina = v_flex()
            .size_full()
            .gap_6()
            .pr_4()
            .overflow_y_scrollbar()
            .child(
                PageHeader::new("Resumen")
                    .subtitle("Saldos actuales e ingresos y gastos del mes")
                    .action(
                        Button::new("resumen-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .etiqueta("Recargar")
                            .on_click(move |_, _, cx| {
                                store_ref.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .when(disponibilidad_inv.hay_cuentas_inversion(), |header| {
                        header.action(
                            Button::new("resumen-invertir")
                                .debug_selector(|| "resumen-invertir".into())
                                .outline()
                                .icon(IconName::TrendingUp)
                                .etiqueta("Invertir")
                                .when_some(
                                    disponibilidad_inv.motivo_no_disponible(),
                                    |b, motivo| b.disabled(true).tooltip(motivo),
                                )
                                .on_click(move |_, window, cx| {
                                    abrir_dialog_inversion(
                                        store_invertir.clone(),
                                        None,
                                        window,
                                        cx,
                                    )
                                }),
                        )
                    })
                    .when(!store.cuentas().is_empty(), |header| {
                        header.action(
                            Button::new("resumen-nuevo")
                                .primary()
                                .icon(IconName::Plus)
                                .etiqueta("Nuevo movimiento")
                                .on_click(move |_, window, cx| {
                                    super::movimientos::formulario::abrir_dialog_movimiento(
                                        store_nuevo.clone(),
                                        None,
                                        window,
                                        cx,
                                    )
                                }),
                        )
                    }),
            );

        let Some((moneda, filtro)) = self.seleccion.resolver(store) else {
            return pagina.child(EmptyState::new(
                "Crea una moneda en Catálogos y luego una cuenta para ver tu resumen.",
            ));
        };
        let hoy = fecha_actual();
        let periodo_hoy = PeriodoMensual::desde_fecha(hoy);
        let filtro_moneda = selector_moneda(
            store.monedas(),
            moneda,
            |this, codigo| this.seleccion.moneda_codigo = Some(codigo),
            cx,
        );
        let situacion = v_flex().gap_3().child(
            encabezado("Situación actual").when_some(filtro_moneda, |el, filtro| el.child(filtro)),
        );
        let actividad = v_flex()
            .gap_3()
            .child(encabezado("Actividad mensual").child(selector_periodo(
                self.seleccion.periodo,
                periodo_hoy,
                |this, periodo| this.seleccion.periodo = periodo,
                cx,
            )));
        let datos = match store.datos_resumen(self.seleccion.periodo, hoy, moneda, recientes::LIMITE)
        {
            Ok(datos) => datos,
            Err(error) => {
                return pagina
                    .child(situacion)
                    .child(actividad.child(error_banner(error.to_string(), cx)));
            }
        };
        let resumen = &datos.financiero;
        let formato = store.formato_numero();
        pagina
            .child(
                situacion
                    .when(store.cuentas().is_empty(), |el| {
                        el.child(EmptyState::new(
                            "Crea tu primera cuenta en Cuentas para registrar movimientos.",
                        ))
                    })
                    .child(indicadores::situacion(resumen, formato)),
            )
            .child(actividad.child(indicadores::actividad(resumen, formato, cx)))
            .child(graficos::render(resumen, formato, cx))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_stretch()
                    .gap_4()
                    .child(presupuesto::render(&datos.presupuesto, &filtro, formato, cx))
                    .child(pendientes::render(resumen, &filtro, formato, cx)),
            )
            .child(recientes::render(store, &datos.recientes, filtro, cx))
    }
}

fn panel(titulo: &'static str, subtitulo: String, base: Rems, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .debug_selector(move || titulo.into())
        .min_w_0()
        .flex_basis(base)
        .flex_grow(1.)
        .gap_3()
        .p_4()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .child(
            v_flex()
                .gap_1()
                .child(div().font_semibold().child(titulo))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(subtitulo),
                ),
        )
}

fn fila_metrica(etiqueta: &'static str, importe: String, color: Hsla, cx: &App) -> Div {
    let tema = cx.theme();
    h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .gap_2()
        .text_sm()
        .child(div().text_color(tema.muted_foreground).child(etiqueta))
        .child(
            div()
                .font_medium()
                .font_family(tema.mono_font_family.clone())
                .text_color(color)
                .child(importe),
        )
}

fn encabezado(titulo: &'static str) -> Div {
    h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_base().font_semibold().child(titulo))
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::ResumenView;
    use crate::format::periodo_actual;
    use crate::test_support::{abrir_store_en_memoria, dibujar, pulsar};
    use gpui_kit::{TestAppContext, px, size};

    #[gpui_kit::test]
    fn resumen_muestra_tarjetas_y_navega_entre_meses(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
        });
        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| ResumenView::new(store, cx));
        cx.simulate_resize(size(px(1150.), px(980.)));
        dibujar(cx);
        let disponible = cx.debug_bounds("Disponible").unwrap();
        let patrimonio = cx.debug_bounds("Patrimonio neto").unwrap();
        assert_eq!(disponible.top(), patrimonio.top());
        assert!(disponible.right() <= patrimonio.left());
        let presupuesto = cx.debug_bounds("Presupuesto de gastos").unwrap();
        let pendientes = cx.debug_bounds("Pendientes del mes").unwrap();
        assert_eq!(presupuesto.bottom(), pendientes.bottom());
        assert!(presupuesto.right() <= pendientes.left());
        pulsar(cx, "mes-anterior");
        assert_eq!(
            vista.read_with(cx, |v, _| v.seleccion.periodo),
            periodo_actual().mes_anterior()
        );
        pulsar(cx, "mes-actual");
        assert_eq!(
            vista.read_with(cx, |v, _| v.seleccion.periodo),
            periodo_actual()
        );
        cx.simulate_resize(size(px(640.), px(980.)));
        dibujar(cx);
        let disponible = cx.debug_bounds("Disponible").unwrap();
        let patrimonio = cx.debug_bounds("Patrimonio neto").unwrap();
        assert!(disponible.bottom() <= patrimonio.top());
        assert!(patrimonio.right() <= px(640.));

        // Sin cuentas de inversión el botón dedicado no aparece; al crear una sí se muestra.
        assert!(cx.debug_bounds("resumen-invertir").is_none());
        let store_ref = vista.read_with(cx, |v, _| v.store.clone());
        store_ref.update(cx, |s, cx| {
            let cop = s.monedas()[0].clone();
            s.crear_cuenta(
                gfp_dominio::entidades::NuevaCuenta {
                    nombre: "Fondo".into(),
                    tipo: gfp_dominio::entidades::TipoCuenta::Inversion,
                    moneda: cop,
                    saldo: 0,
                },
                cx,
            )
            .unwrap();
        });
        dibujar(cx);
        assert!(cx.debug_bounds("resumen-invertir").is_some());
    }

    #[gpui_kit::test]
    fn resumen_muestra_error_de_presupuesto_sin_perder_filtros(cx: &mut TestAppContext) {
        use gfp_dominio::entidades::DireccionFlujo;
        use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let periodo = periodo_actual();
        store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
            let cat_a = s
                .crear_categoria("Vivienda".into(), DireccionFlujo::Salida, cx)
                .unwrap();
            let cat_b = s
                .crear_categoria("Comida".into(), DireccionFlujo::Salida, cx)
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
            s.definir_presupuesto(
                SolicitudPresupuesto {
                    periodo,
                    categoria_id: cat_b.id,
                    codigo_moneda: "USD".into(),
                    monto: 1,
                },
                cx,
            )
            .unwrap();
        });
        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| {
            let mut v = ResumenView::new(store, cx);
            v.seleccion.moneda_codigo = Some("USD".into());
            v
        });
        cx.simulate_resize(size(px(1150.), px(980.)));
        dibujar(cx);
        assert!(cx.debug_bounds("Disponible").is_some());
        assert!(cx.debug_bounds("Presupuesto de gastos").is_some());
        assert!(cx.debug_bounds("error-banner").is_some());
        vista.read_with(cx, |v, _| {
            assert_eq!(v.seleccion.periodo, periodo);
            assert_eq!(v.seleccion.moneda_codigo.as_deref(), Some("USD"));
        });
    }

    #[gpui_kit::test]
    fn recientes_se_actualizan_y_ordenan_por_fecha(cx: &mut TestAppContext) {
        use gfp_dominio::entidades::{
            ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
            NuevaCuenta, TipoCuenta,
        };
        use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let cuenta = store.update(cx, |s, cx| {
            let moneda = s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco".into(),
                    tipo: TipoCuenta::Banco,
                    moneda,
                    saldo: 0,
                },
                cx,
            )
            .unwrap()
        });
        let mes = periodo_actual().mes_anterior();
        let ingreso = |dia| SolicitudMovimiento {
            cuenta_id: cuenta.id,
            categoria_id: None,
            fecha: NaiveDate::from_ymd_opt(mes.anio(), mes.mes().into(), dia).unwrap(),
            monto: Dinero {
                monto: 100,
                moneda: cuenta.moneda.clone(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: format!("Pago del día {dia}"),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        };

        cx.update(gpui_kit::init);
        let (_vista, cx) = cx.add_window_view(|_, cx| ResumenView::new(store.clone(), cx));
        cx.simulate_resize(size(px(1250.), px(2100.)));
        dibujar(cx);
        pulsar(cx, "mes-anterior");
        assert!(cx.debug_bounds("resumen-ver-todos").is_none());

        let ids: Vec<_> = [25, 2, 20, 15, 10, 5, 5]
            .into_iter()
            .map(|dia| {
                store.update(cx, |s, cx| {
                    s.registrar_movimiento(ingreso(dia), cx).unwrap().id
                })
            })
            .collect();
        dibujar(cx);
        // Primero la fecha más nueva y, a igual fecha, el último registro.
        assert!(
            cx.debug_bounds("reciente-1").unwrap().top()
                < cx.debug_bounds("reciente-3").unwrap().top()
        );
        assert!(cx.debug_bounds("reciente-2").is_none());
        assert!(cx.debug_bounds("reciente-6").is_none());
        assert!(cx.debug_bounds("reciente-7").is_some());

        store.update(cx, |s, cx| {
            s.actualizar_movimiento(ids[1], ingreso(28), cx).unwrap()
        });
        dibujar(cx);
        assert!(
            cx.debug_bounds("reciente-2").unwrap().top()
                < cx.debug_bounds("reciente-1").unwrap().top()
        );
        assert!(cx.debug_bounds("reciente-7").is_none());

        store.update(cx, |s, cx| s.eliminar_movimiento(ids[1], cx).unwrap());
        dibujar(cx);
        assert!(cx.debug_bounds("reciente-2").is_none());
        assert!(cx.debug_bounds("reciente-7").is_some());
    }
}
