use gfp_config::{Configuracion, DirectorioApp};
use gfp_dominio::entidades::{
    ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate, NuevaCuenta,
    TipoCuenta,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;
use gpui_kit::{AppContext, Modifiers, TestAppContext, VisualTestContext, px, size};

use super::{GfpApp, Seccion};
use crate::format::periodo_actual;
use crate::store::AppStore;

fn dibujar(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}

fn pulsar(cx: &mut VisualTestContext, selector: &'static str) {
    let centro = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_click(centro, Modifiers::default());
    dibujar(cx);
}

#[gpui_kit::test]
fn accesos_del_resumen_abren_el_presupuesto_y_solo_los_pendientes_del_mes(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let store = AppStore::abrir(dir, Configuracion::default(), ":memory:").unwrap();
    let store = cx.new(|_| store);
    let mes = periodo_actual().mes_anterior();
    let fecha = NaiveDate::from_ymd_opt(mes.anio(), mes.mes().into(), 1).unwrap();
    store.update(cx, |s, cx| {
        let categoria = s
            .crear_categoria("Servicios".into(), DireccionFlujo::Salida, cx)
            .unwrap();
        let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
        let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
        s.definir_presupuesto(
            SolicitudPresupuesto {
                periodo: mes,
                codigo_moneda: cop.codigo.clone(),
                categoria_id: categoria.id,
                monto: 100,
            },
            cx,
        )
        .unwrap();
        for moneda in [cop, usd] {
            let cuenta = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: format!("Banco {}", moneda.codigo),
                        tipo: TipoCuenta::Banco,
                        moneda: moneda.clone(),
                        saldo: 1000,
                    },
                    cx,
                )
                .unwrap();
            for (fecha, estado) in [
                (fecha, EstadoTransaccion::Pendiente),
                (fecha, EstadoTransaccion::Completado),
                (fecha.pred_opt().unwrap(), EstadoTransaccion::Pendiente),
            ] {
                s.registrar_movimiento(
                    SolicitudMovimiento {
                        cuenta_id: cuenta.id,
                        categoria_id: Some(categoria.id),
                        fecha,
                        monto: Dinero {
                            monto: 150,
                            moneda: moneda.clone(),
                        },
                        transaccion: ClasificacionTransaccion::Gasto,
                        tipo: DireccionFlujo::Salida,
                        descripcion: String::new(),
                        estado,
                        cuotas_totales: None,
                    },
                    cx,
                )
                .unwrap();
            }
        }
    });
    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store, cx));
    cx.simulate_resize(size(px(1250.), px(1800.)));
    dibujar(cx);
    assert!(cx.debug_bounds("resumen-excedidas").is_none());
    pulsar(cx, "resumen-ir-pendientes");
    assert_eq!(app.read_with(cx, |a, _| a.seccion_activa), Seccion::Resumen);
    pulsar(cx, "mes-anterior");
    assert!(cx.debug_bounds("resumen-excedidas").is_some());
    let presupuesto = cx.debug_bounds("Presupuesto de gastos").unwrap();
    let pendientes = cx.debug_bounds("Pendientes del mes").unwrap();
    assert_eq!(presupuesto.bottom(), pendientes.bottom());
    assert!(presupuesto.right() <= pendientes.left());

    pulsar(cx, "resumen-ir-pendientes");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Movimientos
    );
    assert!(cx.debug_bounds("mov-row-1").is_some());
    assert!(cx.debug_bounds("mov-row-2").is_none()); // Completado
    assert!(cx.debug_bounds("mov-row-3").is_none()); // Otro mes
    assert!(cx.debug_bounds("mov-row-4").is_none()); // Otra moneda
    // «Ver todos» reemplaza el filtro de pendientes, sin perder mes ni moneda.
    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    assert!(cx.debug_bounds("reciente-1").is_some());
    assert!(cx.debug_bounds("reciente-2").is_some());
    assert!(cx.debug_bounds("reciente-3").is_none());
    assert!(cx.debug_bounds("reciente-4").is_none());
    pulsar(cx, "resumen-ver-todos");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Movimientos
    );
    assert!(cx.debug_bounds("mov-row-1").is_some());
    assert!(cx.debug_bounds("mov-row-2").is_some());
    assert!(cx.debug_bounds("mov-row-3").is_none());
    assert!(cx.debug_bounds("mov-row-4").is_none());
    pulsar(cx, "mov-quitar-filtro-mes");
    assert!(cx.debug_bounds("mov-row-2").is_some());
    assert!(cx.debug_bounds("mov-row-4").is_some());

    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    pulsar(cx, "resumen-ir-presupuesto");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Presupuesto
    );
    assert!(cx.debug_bounds("pres-categoria").is_some());
}

#[gpui_kit::test]
fn recientes_se_actualizan_por_fecha_y_se_limpian_al_cambiar_de_base(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let store = AppStore::abrir(dir, Configuracion::default(), ":memory:").unwrap();
    let store = cx.new(|_| store);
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
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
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
    // Primero la fecha más nueva, y a igual fecha el último registro.
    assert!(
        cx.debug_bounds("reciente-1").unwrap().top() < cx.debug_bounds("reciente-3").unwrap().top()
    );
    assert!(cx.debug_bounds("reciente-2").is_none());
    assert!(cx.debug_bounds("reciente-6").is_none());
    assert!(cx.debug_bounds("reciente-7").is_some());

    store.update(cx, |s, cx| {
        s.actualizar_movimiento(ids[1], ingreso(28), cx).unwrap()
    });
    dibujar(cx);
    assert!(
        cx.debug_bounds("reciente-2").unwrap().top() < cx.debug_bounds("reciente-1").unwrap().top()
    );
    assert!(cx.debug_bounds("reciente-7").is_none());
    store.update(cx, |s, cx| s.eliminar_movimiento(ids[1], cx).unwrap());
    dibujar(cx);
    assert!(cx.debug_bounds("reciente-2").is_none());
    assert!(cx.debug_bounds("reciente-7").is_some());

    pulsar(cx, "resumen-ver-todos");
    assert!(cx.debug_bounds("mov-row-6").is_some());
    assert!(cx.debug_bounds("mov-quitar-filtro-mes").is_some());
    store.update(cx, |s, cx| {
        s.crear_base_datos("otra", cx).unwrap();
        s.crear_moneda("COP".into(), 0, cx).unwrap();
    });
    dibujar(cx);
    assert!(cx.debug_bounds("mov-quitar-filtro-mes").is_none());
    assert!(cx.debug_bounds("mov-row-1").is_none());
    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    assert!(cx.debug_bounds("mes-actual").is_none());
    assert!(cx.debug_bounds("resumen-ver-todos").is_none());
}

#[gpui_kit::test]
fn navegacion_con_moneda_no_predeterminada_descarte_de_filtros_y_cambio_de_base(
    cx: &mut TestAppContext,
) {
    use gfp_dominio::entidades::PeriodoMensual;

    let tmp = tempfile::tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let mut config = Configuracion::default();
    config.formato.moneda_predeterminada = Some("COP".into());
    let store = AppStore::abrir(dir, config, ":memory:").unwrap();
    let store = cx.new(|_| store);

    let mes_pasado = periodo_actual().mes_anterior();
    let fecha_mes = NaiveDate::from_ymd_opt(mes_pasado.anio(), mes_pasado.mes().into(), 10).unwrap();

    let (cta_cop, cta_temp, _eur_mov) = store.update(cx, |s, cx| {
        let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
        let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
        let _eur = s.crear_moneda("EUR".into(), 2, cx).unwrap();
        let cat = s
            .crear_categoria("Servicios".into(), DireccionFlujo::Salida, cx)
            .unwrap();
        let cta_cop = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco COP".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop.clone(),
                    saldo: 500_000,
                },
                cx,
            )
            .unwrap();
        let cta_usd = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco USD".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: usd.clone(),
                    saldo: 100_000,
                },
                cx,
            )
            .unwrap();
        let cta_temp = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Caja temporal".into(),
                    tipo: TipoCuenta::Efectivo,
                    moneda: cop.clone(),
                    saldo: 0,
                },
                cx,
            )
            .unwrap();

        s.definir_presupuesto(
            SolicitudPresupuesto {
                periodo: mes_pasado,
                categoria_id: cat.id,
                codigo_moneda: "USD".into(),
                monto: 10_000,
            },
            cx,
        )
        .unwrap();

        // Movimiento 1: gasto pendiente USD en mes pasado
        s.registrar_movimiento(
            SolicitudMovimiento {
                cuenta_id: cta_usd.id,
                categoria_id: Some(cat.id),
                fecha: fecha_mes,
                monto: Dinero {
                    monto: 2_500,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Pendiente USD".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();
        // Movimiento 2: gasto completado USD en mes pasado
        s.registrar_movimiento(
            SolicitudMovimiento {
                cuenta_id: cta_usd.id,
                categoria_id: Some(cat.id),
                fecha: fecha_mes,
                monto: Dinero {
                    monto: 4_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Completado USD".into(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();
        // Movimiento 3: transferencia pendiente USD (no cuenta en «Ver pendientes», sí en «Ver todos»)
        s.registrar_movimiento(
            SolicitudMovimiento {
                cuenta_id: cta_usd.id,
                categoria_id: None,
                fecha: fecha_mes,
                monto: Dinero {
                    monto: 1_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Transferencia,
                tipo: DireccionFlujo::Salida,
                descripcion: "Transf USD".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();
        // Movimiento 4: gasto pendiente COP en mes pasado (otra moneda)
        s.registrar_movimiento(
            SolicitudMovimiento {
                cuenta_id: cta_cop.id,
                categoria_id: Some(cat.id),
                fecha: fecha_mes,
                monto: Dinero {
                    monto: 9_000,
                    moneda: cop,
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Pendiente COP".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();

        (cta_cop.id, cta_temp.id, ())
    });

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
    cx.simulate_resize(size(px(1250.), px(1800.)));

    // Fijar filtro de cuenta previo en Movimientos y seleccionar moneda no predeterminada (USD) + mes pasado en Resumen
    app.update(cx, |a, cx| {
        a.movimientos
            .update(cx, |m, cx| m.establecer_filtro_cuenta_prueba(Some(cta_cop), cx));
        a.resumen.update(cx, |r, cx| {
            r.establecer_seleccion_prueba(mes_pasado, Some("USD".into()), cx)
        });
    });
    dibujar(cx);

    // 1. Navegar a Presupuesto con moneda no predeterminada y mes pasado
    pulsar(cx, "resumen-ir-presupuesto");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Presupuesto
    );
    app.read_with(cx, |a, cx| {
        let p = a.presupuesto.read(cx);
        assert_eq!(p.seleccion_prueba(), (mes_pasado, Some("USD")));
    });

    // 2. Volver a Resumen y comprobar que conserva contexto; ir a «Ver pendientes»
    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        assert_eq!(
            a.resumen.read(cx).seleccion_prueba(),
            (mes_pasado, Some("USD"))
        );
    });
    pulsar(cx, "resumen-ir-pendientes");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Movimientos
    );
    app.read_with(cx, |a, cx| {
        // Abrir desde Resumen limpió el filtro de cuenta anterior
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), None);
    });
    assert!(cx.debug_bounds("mov-row-1").is_some()); // Pendiente USD
    assert!(cx.debug_bounds("mov-row-2").is_none()); // Completado USD
    assert!(cx.debug_bounds("mov-row-3").is_none()); // Transferencia pendiente USD
    assert!(cx.debug_bounds("mov-row-4").is_none()); // Pendiente COP

    // 3. Volver a Resumen e ir a «Ver todos»: incluye completados y transferencias de USD del mes
    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    pulsar(cx, "resumen-ver-todos");
    assert!(cx.debug_bounds("mov-row-1").is_some());
    assert!(cx.debug_bounds("mov-row-2").is_some());
    assert!(cx.debug_bounds("mov-row-3").is_some());
    assert!(cx.debug_bounds("mov-row-4").is_none());

    // 4. Eliminar moneda EUR seleccionada limpia solo el filtro de moneda, conservando una cuenta válida en Movimientos
    app.update(cx, |a, cx| {
        a.resumen.update(cx, |r, cx| {
            r.establecer_seleccion_prueba(mes_pasado, Some("EUR".into()), cx)
        });
        a.movimientos.update(cx, |m, cx| {
            m.abrir_filtrados(
                &crate::views::FiltroMovimientos {
                    mes: crate::views::FiltroMensual {
                        periodo: mes_pasado,
                        codigo_moneda: "EUR".into(),
                    },
                    solo_pendientes: false,
                },
                cx,
            );
            m.establecer_filtro_cuenta_prueba(Some(cta_cop), cx);
        });
    });
    store.update(cx, |s, cx| {
        s.eliminar_moneda("EUR", cx).unwrap();
    });
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        assert_eq!(a.resumen.read(cx).seleccion_prueba(), (mes_pasado, None));
        assert!(a.movimientos.read(cx).filtro_mes_prueba().is_none());
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), Some(cta_cop));
    });

    // 5. Eliminar la cuenta filtrada limpia filtro_cuenta
    app.update(cx, |a, cx| {
        a.movimientos
            .update(cx, |m, cx| m.establecer_filtro_cuenta_prueba(Some(cta_temp), cx));
    });
    store.update(cx, |s, cx| {
        s.eliminar_cuenta(cta_temp, cx).unwrap();
    });
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), None);
    });

    // 6. Cambiar a una base vacía (sin monedas) reinicia todas las vistas sin pánico
    store.update(cx, |s, cx| {
        s.crear_base_datos("vacia", cx).unwrap();
    });
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        let actual = PeriodoMensual::desde_fecha(crate::format::fecha_actual());
        assert_eq!(a.resumen.read(cx).seleccion_prueba(), (actual, None));
        assert_eq!(a.presupuesto.read(cx).seleccion_prueba(), (actual, None));
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), None);
        assert!(a.movimientos.read(cx).filtro_mes_prueba().is_none());
    });
    // Renderizar Resumen y Presupuesto sin monedas (estado vacío)
    for seccion in [Seccion::Resumen, Seccion::Presupuesto] {
        app.update(cx, |a, cx| a.seleccionar(seccion, cx));
        dibujar(cx);
    }
}

#[gpui_kit::test]
fn barra_de_titulo_muestra_logo_de_la_aplicacion(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let store = AppStore::abrir(dir, Configuracion::default(), ":memory:").unwrap();
    let store = cx.new(|_| store);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
    cx.simulate_resize(size(px(1250.), px(900.)));
    dibujar(cx);

    let altura = crate::components::title_bar::altura_barra_titulo(px(16.));
    let logo = cx
        .debug_bounds("gfp-logo")
        .expect("debe renderizar el logo en la barra de título");
    let nombre_db = cx
        .debug_bounds("title-bar-db-name")
        .expect("debe renderizar el nombre de la base de datos");
    assert!(logo.size.width > px(0.) && logo.size.height > px(0.));
    assert!(logo.bottom() <= altura);
    assert!(nombre_db.size.width > px(0.) && nombre_db.size.height > px(0.));
    assert!(nombre_db.bottom() <= altura);
    assert_eq!(
        app.read_with(cx, |a, _| a.titulo_ventana_actual.clone()),
        "GFP · Memoria"
    );

    let ruta_negocio = store.update(cx, |s, cx| s.crear_base_datos("negocio", cx).unwrap());
    dibujar(cx);
    assert_eq!(
        app.read_with(cx, |a, _| a.titulo_ventana_actual.clone()),
        "GFP · negocio"
    );
    assert!(cx.debug_bounds("gfp-logo").is_some());
    assert!(cx.debug_bounds("title-bar-db-name").is_some());

    store.update(cx, |s, cx| {
        s.renombrar_base_datos(&ruta_negocio, "empresa", cx)
            .unwrap()
    });
    dibujar(cx);
    assert_eq!(
        app.read_with(cx, |a, _| a.titulo_ventana_actual.clone()),
        "GFP · empresa"
    );
    assert!(cx.debug_bounds("gfp-logo").is_some());
    assert!(cx.debug_bounds("title-bar-db-name").is_some());
}
