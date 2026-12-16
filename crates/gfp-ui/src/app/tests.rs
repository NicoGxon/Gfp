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
