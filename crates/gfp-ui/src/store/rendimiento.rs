use std::time::Instant;

use gfp_config::{Configuracion, DirectorioApp};
use gfp_db::BaseDatosSqlite;
use gfp_dominio::entidades::{
    CategoriaId, ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo, EstadoTransaccion,
    Moneda, NaiveDate, NuevaCategoria, NuevaCuenta, NuevoMovimiento, NuevoPresupuesto,
    PeriodoMensual, TipoCuenta,
};
use gfp_dominio::repositorios::{
    RepositorioCategorias, RepositorioCuentas, RepositorioMonedas, RepositorioMovimientos,
    RepositorioPresupuestos,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gpui_kit::{AppContext, TestAppContext};

use super::AppStore;

/// Medición reproducible de rendimiento del store (SQLite, cálculo y búsquedas) con datos sintéticos.
/// Ejecutar con:
/// `cargo test --release --locked -p gfp-ui --features bench store::rendimiento -- --nocapture`
#[gpui_kit::test]
fn medir_rendimiento_store(cx: &mut TestAppContext) {
    let cop = Moneda {
        codigo: "COP".into(),
        decimales: 0,
    };
    let usd = Moneda {
        codigo: "USD".into(),
        decimales: 2,
    };
    let hoy = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
    let mes_reciente = PeriodoMensual::nuevo(2026, 12).unwrap();
    let mes_antiguo = PeriodoMensual::nuevo(2023, 6).unwrap();

    for volumen in [1_000usize, 10_000, 100_000] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let ruta_db = dir.ruta_database("bench.db");
        let ruta_str = ruta_db.to_string_lossy().to_string();

        // Poblar SQLite sintético en una transacción: 2 monedas, 12 cuentas, 30 categorías, 60 meses.
        let mut cuenta_ids_cop = Vec::new();
        let mut cat_gasto_ids = Vec::new();
        let mut cat_ingreso_ids = Vec::new();
        {
            let db = BaseDatosSqlite::abrir(&ruta_str).unwrap();
            db.ejecutar_en_transaccion(|| {
                let mut repo_mon = db.monedas();
                let mut repo_cta = db.cuentas();
                let mut repo_cat = db.categorias();
                let mut repo_pres = db.presupuestos();
                let mut repo_mov = db.movimientos();

                repo_mon.guardar(cop.clone())?;
                repo_mon.guardar(usd.clone())?;

                for i in 0..12 {
                    let moneda = if i < 8 { cop.clone() } else { usd.clone() };
                    let tipo = match i % 4 {
                        0 => TipoCuenta::Efectivo,
                        1 => TipoCuenta::Banco,
                        2 => TipoCuenta::Inversion,
                        _ => TipoCuenta::TarjetaCredito,
                    };
                    let c = repo_cta.guardar(NuevaCuenta {
                        nombre: format!("Cuenta {i:02}"),
                        tipo,
                        moneda,
                        saldo: if i % 4 == 3 { -50_000 } else { 500_000 },
                    })?;
                    if i < 8 {
                        cuenta_ids_cop.push(c.id);
                    }
                }

                for i in 0..30 {
                    let tipo = if i < 22 {
                        DireccionFlujo::Salida
                    } else {
                        DireccionFlujo::Entrada
                    };
                    let cat = repo_cat.guardar(NuevaCategoria {
                        nombre: format!("Categoría {i:02}"),
                        tipo: tipo.clone(),
                    })?;
                    if tipo == DireccionFlujo::Salida {
                        cat_gasto_ids.push(cat.id);
                    } else {
                        cat_ingreso_ids.push(cat.id);
                    }
                }

                for periodo in [mes_reciente, mes_antiguo] {
                    for &cat_id in cat_gasto_ids.iter().take(12) {
                        repo_pres.guardar(NuevoPresupuesto {
                            periodo,
                            categoria_id: cat_id,
                            monto: Dinero {
                                monto: 200_000,
                                moneda: cop.clone(),
                            },
                        })?;
                    }
                }

                // Distribuir movimientos deterministamente en 60 meses (2022-01..=2026-12)
                for idx in 0..volumen {
                    let mes_offset = (idx % 60) as i32;
                    let anio = 2022 + mes_offset / 12;
                    let mes = (mes_offset % 12) as u32 + 1;
                    let dia = (idx % 28) as u32 + 1;
                    let fecha = NaiveDate::from_ymd_opt(anio, mes, dia).unwrap();
                    let es_usd = idx % 5 == 0;
                    let moneda = if es_usd { usd.clone() } else { cop.clone() };
                    let cuenta_id = if es_usd {
                        CuentaId(9 + (idx % 4) as i64)
                    } else {
                        cuenta_ids_cop[idx % cuenta_ids_cop.len()]
                    };
                    let (transaccion, tipo, categoria_id) = match idx % 10 {
                        0 => (
                            ClasificacionTransaccion::Transferencia,
                            DireccionFlujo::Salida,
                            None,
                        ),
                        1 | 2 => (
                            ClasificacionTransaccion::Ingreso,
                            DireccionFlujo::Entrada,
                            Some(cat_ingreso_ids[idx % cat_ingreso_ids.len()]),
                        ),
                        9 => (
                            ClasificacionTransaccion::Gasto,
                            DireccionFlujo::Salida,
                            None,
                        ),
                        _ => (
                            ClasificacionTransaccion::Gasto,
                            DireccionFlujo::Salida,
                            Some(cat_gasto_ids[idx % cat_gasto_ids.len()]),
                        ),
                    };
                    let estado = if idx % 17 == 0 {
                        EstadoTransaccion::Pendiente
                    } else {
                        EstadoTransaccion::Completado
                    };
                    repo_mov.guardar(NuevoMovimiento {
                        fecha,
                        monto: Dinero {
                            monto: 1_000 + (idx % 9_000) as i64,
                            moneda,
                        },
                        cuenta_id,
                        categoria_id,
                        transaccion,
                        tipo,
                        descripcion: format!("Mov {idx}"),
                        estado,
                        movimiento_asociado_id: None,
                        deuda_id: None,
                        cuotas_totales: None,
                    })?;
                }
                Ok(())
            })
            .unwrap();
        }

        let t_carga = Instant::now();
        let config = Configuracion::cargar(&dir).unwrap();
        let store = AppStore::abrir(dir, config, &ruta_str).unwrap();
        let ms_carga = t_carga.elapsed().as_secs_f64() * 1000.0;

        let store = cx.new(|_| store);

        let iters = 20u32;
        let (ms_res_reciente, ms_res_antiguo, ms_presupuesto, ms_nombres) =
            store.read_with(cx, |s, _| {
                let t = Instant::now();
                let mut acc = 0i64;
                for _ in 0..iters {
                    let r = s.datos_resumen(mes_reciente, hoy, &cop, 5).unwrap();
                    acc = acc.wrapping_add(
                        r.financiero.actividad().gastos + r.recientes.len() as i64,
                    );
                }
                let ms_res_reciente = t.elapsed().as_secs_f64() * 1000.0 / f64::from(iters);

                let t = Instant::now();
                for _ in 0..iters {
                    let r = s.datos_resumen(mes_antiguo, hoy, &cop, 5).unwrap();
                    acc = acc.wrapping_add(
                        r.financiero.actividad().gastos + r.recientes.len() as i64,
                    );
                }
                let ms_res_antiguo = t.elapsed().as_secs_f64() * 1000.0 / f64::from(iters);

                let t = Instant::now();
                for _ in 0..iters {
                    let p = s.resumen_presupuesto_mensual(mes_reciente, &cop).unwrap();
                    acc = acc.wrapping_add(p.gastos.real);
                }
                let ms_presupuesto = t.elapsed().as_secs_f64() * 1000.0 / f64::from(iters);

                // Resolución de nombres sobre las filas del mes reciente
                let filas_mes = s.movimientos_del_periodo(mes_reciente);
                let t = Instant::now();
                let mut bytes = 0usize;
                for _ in 0..iters {
                    for m in filas_mes {
                        bytes += s.nombre_cuenta(m.cuenta_id).len();
                        bytes += s.categoria_movimiento(m).len();
                    }
                }
                let ms_nombres = t.elapsed().as_secs_f64() * 1000.0 / f64::from(iters);
                std::hint::black_box((acc, bytes));
                (ms_res_reciente, ms_res_antiguo, ms_presupuesto, ms_nombres)
            });

        let t_mut = Instant::now();
        store.update(cx, |s, cx| {
            s.registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cuenta_ids_cop[0],
                    categoria_id: Some(CategoriaId(cat_gasto_ids[0].0)),
                    fecha: hoy,
                    monto: Dinero {
                        monto: 5_000,
                        moneda: cop.clone(),
                    },
                    transaccion: ClasificacionTransaccion::Gasto,
                    tipo: DireccionFlujo::Salida,
                    descripcion: "Mutación bench".into(),
                    estado: EstadoTransaccion::Completado,
                    cuotas_totales: None,
                },
                cx,
            )
            .unwrap();
        });
        let ms_mut = t_mut.elapsed().as_secs_f64() * 1000.0;

        println!(
            "BENCH n={volumen:>7} | carga={ms_carga:7.2}ms | res_reciente={ms_res_reciente:6.3}ms | res_antiguo={ms_res_antiguo:6.3}ms | presupuesto={ms_presupuesto:6.3}ms | nombres_mes={ms_nombres:6.3}ms | mutacion={ms_mut:7.2}ms"
        );
    }
}
