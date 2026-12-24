use gfp_config::Configuracion;
use gfp_dominio::entidades::{
    ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate, NuevaCuenta,
    PeriodoMensual, TipoCuenta,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;
use gpui_kit::{TestAppContext, px, size};

use super::{GfpApp, Seccion};
use crate::format::{fecha_actual, periodo_actual};
use crate::test_support::{
    abrir_store_en_memoria, abrir_store_en_memoria_con_config, dibujar, pulsar,
};

#[gpui_kit::test]
fn navegacion_desde_resumen_sincroniza_contexto_y_descarta_filtros_previos(
    cx: &mut TestAppContext,
) {
    let mut config = Configuracion::default();
    config.formato.moneda_predeterminada = Some("COP".into());
    let (_tmp, store) = abrir_store_en_memoria_con_config(config, cx);

    let mes_pasado = periodo_actual().mes_anterior();
    let fecha_mes =
        NaiveDate::from_ymd_opt(mes_pasado.anio(), mes_pasado.mes().into(), 10).unwrap();

    let cta_cop = store.update(cx, |s, cx| {
        let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
        let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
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

        s.definir_presupuesto(
            SolicitudPresupuesto {
                periodo: mes_pasado,
                categoria_id: cat.id,
                codigo_moneda: "USD".into(),
                monto: 3_000,
            },
            cx,
        )
        .unwrap();

        // mov-1: gasto pendiente USD en mes pasado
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
        // mov-2: gasto completado USD en mes pasado (supera el presupuesto de 3_000)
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
        // mov-3: gasto pendiente COP en mes pasado (otra moneda)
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

        cta_cop.id
    });

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store, cx));
    cx.simulate_resize(size(px(1250.), px(1800.)));
    dibujar(cx);

    // En el mes actual sin pendientes ni presupuesto excedido, «Ver pendientes» no navega.
    assert!(cx.debug_bounds("resumen-excedidas").is_none());
    pulsar(cx, "resumen-ir-pendientes");
    assert_eq!(app.read_with(cx, |a, _| a.seccion_activa), Seccion::Resumen);

    // Fijar filtro de cuenta previo en Movimientos y cambiar Resumen a moneda no predeterminada (USD) + mes pasado.
    app.update(cx, |a, cx| {
        a.movimientos
            .update(cx, |m, cx| m.establecer_filtro_cuenta_prueba(Some(cta_cop), cx));
        a.resumen.update(cx, |r, cx| {
            r.establecer_seleccion_prueba(mes_pasado, Some("USD".into()), cx)
        });
    });
    dibujar(cx);

    assert!(cx.debug_bounds("resumen-excedidas").is_some());
    let presupuesto = cx.debug_bounds("Presupuesto de gastos").unwrap();
    let pendientes = cx.debug_bounds("Pendientes del mes").unwrap();
    assert_eq!(presupuesto.bottom(), pendientes.bottom());
    assert!(presupuesto.right() <= pendientes.left());

    // 1. Navegar a Presupuesto conserva mes pasado y moneda no predeterminada (USD).
    pulsar(cx, "resumen-ir-presupuesto");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Presupuesto
    );
    app.read_with(cx, |a, cx| {
        assert_eq!(
            a.presupuesto.read(cx).seleccion_prueba(),
            (mes_pasado, Some("USD"))
        );
    });
    assert!(cx.debug_bounds("pres-categoria").is_some());

    // 2. Volver a Resumen e ir a «Ver pendientes» limpia el filtro de cuenta previo y filtra a pendientes USD.
    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    assert!(cx.debug_bounds("reciente-1").is_some());
    assert!(cx.debug_bounds("reciente-2").is_some());
    assert!(cx.debug_bounds("reciente-3").is_none());

    pulsar(cx, "resumen-ir-pendientes");
    assert_eq!(
        app.read_with(cx, |a, _| a.seccion_activa),
        Seccion::Movimientos
    );
    app.read_with(cx, |a, cx| {
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), None);
    });
    assert!(cx.debug_bounds("mov-row-1").is_some());
    assert!(cx.debug_bounds("mov-row-2").is_none());
    assert!(cx.debug_bounds("mov-row-3").is_none());

    // 3. «Ver todos» reemplaza el filtro de pendientes conservando mes y moneda; quitar filtro libera todo.
    app.update(cx, |a, cx| a.seleccionar(Seccion::Resumen, cx));
    dibujar(cx);
    pulsar(cx, "resumen-ver-todos");
    assert!(cx.debug_bounds("mov-row-1").is_some());
    assert!(cx.debug_bounds("mov-row-2").is_some());
    assert!(cx.debug_bounds("mov-row-3").is_none());

    pulsar(cx, "mov-quitar-filtro-mes");
    assert!(cx.debug_bounds("mov-row-3").is_some());
}

#[gpui_kit::test]
fn recientes_se_actualizan_por_fecha_y_se_limpian_al_cambiar_de_base(cx: &mut TestAppContext) {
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
fn cambios_en_store_sanean_filtros_obsoletos_y_reinician_vistas_al_cambiar_base(
    cx: &mut TestAppContext,
) {
    let (_tmp, store) = abrir_store_en_memoria(cx);
    let mes_pasado = periodo_actual().mes_anterior();

    let (cta_cop, cta_temp) = store.update(cx, |s, cx| {
        let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
        s.crear_moneda("EUR".into(), 2, cx).unwrap();
        let cta_cop = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco COP".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop.clone(),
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
                    moneda: cop,
                    saldo: 0,
                },
                cx,
            )
            .unwrap();
        (cta_cop.id, cta_temp.id)
    });

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
    cx.simulate_resize(size(px(1250.), px(900.)));

    // 1. Eliminar una moneda filtrada limpia solo el filtro de moneda/mes y conserva una cuenta válida.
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
    store.update(cx, |s, cx| s.eliminar_moneda("EUR", cx).unwrap());
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        assert_eq!(a.resumen.read(cx).seleccion_prueba(), (mes_pasado, None));
        assert!(a.movimientos.read(cx).filtro_mes_prueba().is_none());
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), Some(cta_cop));
    });

    // 2. Eliminar la cuenta filtrada limpia `filtro_cuenta`.
    app.update(cx, |a, cx| {
        a.movimientos
            .update(cx, |m, cx| m.establecer_filtro_cuenta_prueba(Some(cta_temp), cx));
    });
    store.update(cx, |s, cx| s.eliminar_cuenta(cta_temp, cx).unwrap());
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), None);
    });

    // 3. Cambiar a una base vacía reinicia todas las vistas y renderiza estados vacíos sin pánico.
    store.update(cx, |s, cx| {
        s.crear_base_datos("vacia", cx).unwrap();
    });
    dibujar(cx);
    app.read_with(cx, |a, cx| {
        let actual = PeriodoMensual::desde_fecha(fecha_actual());
        assert_eq!(a.resumen.read(cx).seleccion_prueba(), (actual, None));
        assert_eq!(a.presupuesto.read(cx).seleccion_prueba(), (actual, None));
        assert_eq!(a.movimientos.read(cx).filtro_cuenta_prueba(), None);
        assert!(a.movimientos.read(cx).filtro_mes_prueba().is_none());
    });
    for seccion in [Seccion::Resumen, Seccion::Presupuesto] {
        app.update(cx, |a, cx| a.seleccionar(seccion, cx));
        dibujar(cx);
    }
}

#[gpui_kit::test]
fn titulo_ventana_se_sincroniza_al_crear_y_renombrar_base_datos(cx: &mut TestAppContext) {
    let (_tmp, store) = abrir_store_en_memoria(cx);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
    cx.simulate_resize(size(px(1250.), px(900.)));
    dibujar(cx);

    assert!(cx.debug_bounds("title-bar-db-name").is_some());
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

    store.update(cx, |s, cx| {
        s.renombrar_base_datos(&ruta_negocio, "empresa", cx)
            .unwrap()
    });
    dibujar(cx);
    assert_eq!(
        app.read_with(cx, |a, _| a.titulo_ventana_actual.clone()),
        "GFP · empresa"
    );
}

#[gpui_kit::test]
fn boton_actualizacion_aparece_solo_cuando_existe_nueva_version(cx: &mut TestAppContext) {
    use crate::actualizador::EstadoActualizacion;
    use gfp_updater::ActualizacionDisponible;

    let (_tmp, store) = abrir_store_en_memoria(cx);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
    cx.simulate_resize(size(px(1250.), px(900.)));
    dibujar(cx);

    // Sin actualización disponible, el botón no se renderiza.
    assert!(cx.debug_bounds("title-bar-update-btn").is_none());

    let info = ActualizacionDisponible {
        version: "0.2.0".into(),
        tag: "v0.2.0".into(),
        url_descarga: "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp-x86_64-unknown-linux-gnu.tar.gz".into(),
        sha256: "a".repeat(64),
        tamano_bytes: Some(1024),
        url_notas: None,
        origen_local_permitido: false,
    };

    app.update(cx, |a, cx| {
        a.actualizador.update(cx, |ctrl, cx| {
            ctrl.establecer_estado_prueba(EstadoActualizacion::Disponible(info.clone()), cx);
        });
    });
    dibujar(cx);
    assert!(cx.debug_bounds("title-bar-update-btn").is_some());

    app.update(cx, |a, cx| {
        a.actualizador.update(cx, |ctrl, cx| {
            ctrl.establecer_estado_prueba(EstadoActualizacion::Actualizando(info), cx);
        });
    });
    dibujar(cx);
    assert!(cx.debug_bounds("title-bar-update-btn").is_some());

    app.update(cx, |a, cx| {
        a.actualizador.update(cx, |ctrl, cx| {
            ctrl.establecer_estado_prueba(EstadoActualizacion::AlDia, cx);
        });
    });
    dibujar(cx);
    assert!(cx.debug_bounds("title-bar-update-btn").is_none());
}
