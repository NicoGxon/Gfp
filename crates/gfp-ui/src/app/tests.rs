use gfp_config::Configuracion;
use gfp_dominio::entidades::{
    ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
    NuevaCuenta, PeriodoMensual, TipoCuenta,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;
use gpui_kit::{Entity, TestAppContext, px, size};
use tempfile::TempDir;

use super::{GfpApp, Seccion};
use crate::format::{fecha_actual, periodo_actual};
use crate::store::AppStore;
use crate::test_support::{
    abrir_store_en_memoria, abrir_store_en_memoria_con_config, dibujar, info_actualizacion_prueba,
    pulsar,
};

fn preparar_store_navegacion(
    cx: &mut TestAppContext,
) -> (TempDir, Entity<AppStore>, PeriodoMensual, CuentaId) {
    let mut config = Configuracion::default();
    config.formato.moneda_predeterminada = Some("COP".into());
    let (tmp, store) = abrir_store_en_memoria_con_config(config, cx);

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

    (tmp, store, mes_pasado, cta_cop)
}

#[gpui_kit::test]
fn navegacion_desde_resumen_a_presupuesto_conserva_mes_y_moneda(cx: &mut TestAppContext) {
    let (_tmp, store, mes_pasado, _cta_cop) = preparar_store_navegacion(cx);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store, cx));
    cx.simulate_resize(size(px(1250.), px(1800.)));
    dibujar(cx);

    // En el mes actual sin presupuesto excedido ni pendientes, «Ver pendientes» no navega.
    assert!(cx.debug_bounds("resumen-excedidas").is_none());
    pulsar(cx, "resumen-ir-pendientes");
    assert_eq!(app.read_with(cx, |a, _| a.seccion_activa), Seccion::Resumen);

    // Cambiar Resumen a moneda no predeterminada (USD) + mes pasado.
    app.update(cx, |a, cx| {
        a.resumen.update(cx, |r, cx| {
            r.establecer_seleccion_prueba(mes_pasado, Some("USD".into()), cx)
        });
    });
    dibujar(cx);
    assert!(cx.debug_bounds("resumen-excedidas").is_some());

    // Navegar a Presupuesto conserva mes pasado y moneda USD.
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
}

#[gpui_kit::test]
fn navegacion_desde_resumen_a_movimientos_sincroniza_filtros_y_descarta_cuenta_previa(
    cx: &mut TestAppContext,
) {
    let (_tmp, store, mes_pasado, cta_cop) = preparar_store_navegacion(cx);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store, cx));
    cx.simulate_resize(size(px(1250.), px(1800.)));

    app.update(cx, |a, cx| {
        a.movimientos
            .update(cx, |m, cx| m.establecer_filtro_cuenta_prueba(Some(cta_cop), cx));
        a.resumen.update(cx, |r, cx| {
            r.establecer_seleccion_prueba(mes_pasado, Some("USD".into()), cx)
        });
    });
    dibujar(cx);

    // Recientes en Resumen respetan la moneda activa (USD: mov-1 y mov-2, no mov-3 COP).
    assert!(cx.debug_bounds("reciente-1").is_some());
    assert!(cx.debug_bounds("reciente-2").is_some());
    assert!(cx.debug_bounds("reciente-3").is_none());

    // 1. «Ver pendientes» limpia el filtro de cuenta previo y filtra a pendientes USD.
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

    // 2. «Ver todos» reemplaza el filtro de pendientes conservando mes y moneda; quitar filtro libera todo.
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

    let (_tmp, store) = abrir_store_en_memoria(cx);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store.clone(), cx));
    cx.simulate_resize(size(px(1250.), px(900.)));
    dibujar(cx);

    // Sin actualización disponible, el botón no se renderiza.
    assert!(cx.debug_bounds("title-bar-update-btn").is_none());

    let info = info_actualizacion_prueba("0.2.0");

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

#[gpui_kit::test]
fn app_respeta_config_inicial_y_cambia_de_seccion(cx: &mut TestAppContext) {
    let mut config = Configuracion::default();
    config.formato.vista_inicial = Seccion::Cuentas;
    config.apariencia.sidebar_colapsada_inicio = true;
    let (_tmp, store) = abrir_store_en_memoria_con_config(config, cx);

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| GfpApp::new(store, cx));
    cx.simulate_resize(size(px(1200.), px(900.)));
    dibujar(cx);

    app.read_with(cx, |a, _| {
        assert_eq!(a.seccion_activa, Seccion::Cuentas);
        assert!(a.sidebar_collapsed);
    });

    // Cambiar de sección a Catálogos actualiza el contenido renderizado.
    app.update(cx, |a, cx| a.seleccionar(Seccion::Catalogos, cx));
    dibujar(cx);
    assert_eq!(app.read_with(cx, |a, _| a.seccion_activa), Seccion::Catalogos);
    assert!(cx.debug_bounds("catalogos-nuevo").is_some());
}

#[gpui_kit::test]
fn app_muestra_banner_de_error_de_store_y_limpia_args_reinicio_al_cambiar_base(
    cx: &mut TestAppContext,
) {
    use std::ffi::OsString;
    use std::fs;

    use crate::test_support::abrir_store_en_disco;

    let (_tmp, dir, store) = abrir_store_en_disco(cx);
    let origen = dir.db_por_defecto();

    cx.update(gpui_kit::init);
    let (app, cx) = cx.add_window_view(|_, cx| {
        GfpApp::new_con_args(
            store.clone(),
            vec![OsString::from("--"), OsString::from("/tmp/cli.db")],
            cx,
        )
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    dibujar(cx);

    assert!(cx.debug_bounds("error-banner").is_none());
    assert!(app.read_with(cx, |a, cx| a.actualizador.read(cx).tiene_args_reinicio_prueba()));

    // Cambiar de base de datos limpia los argumentos de reinicio CLI para no reabrir la base antigua.
    store.update(cx, |s, cx| {
        s.crear_base_datos("secundaria", cx).unwrap();
    });
    dibujar(cx);
    assert!(!app.read_with(cx, |a, cx| a.actualizador.read(cx).tiene_args_reinicio_prueba()));

    // Si el store pierde conexión y falla al recargar, GfpApp renderiza el error-banner global.
    let activa = dir.ruta_database("secundaria");
    fs::write(&activa, b"archivo corrupto").unwrap();
    store.update(cx, |s, cx| {
        let _ = s.renombrar_base_datos(&activa, "fallida", cx);
        s.recargar(cx);
    });
    dibujar(cx);
    assert!(cx.debug_bounds("error-banner").is_some());

    // Reconectar a la base sana inicial limpia el error global.
    store.update(cx, |s, cx| {
        s.cambiar_base_datos(origen, cx).unwrap();
    });
    dibujar(cx);
    assert!(cx.debug_bounds("error-banner").is_none());
}
