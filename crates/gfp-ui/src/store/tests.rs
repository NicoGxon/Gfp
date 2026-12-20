use std::{fs, path::Path};

use gfp_config::{Configuracion, DirectorioApp};
use gpui_kit::{AppContext, Entity, TestAppContext};
use rusqlite::{Connection, OpenFlags};
use tempfile::tempdir;

use super::AppStore;

fn abrir_store(raiz: &Path, cx: &mut TestAppContext) -> (DirectorioApp, Entity<AppStore>) {
    let dir = DirectorioApp::desde_raiz(raiz.to_owned()).unwrap();
    let config = Configuracion::cargar(&dir).unwrap();
    let ruta = dir.db_por_defecto();
    let store = AppStore::abrir(dir.clone(), config, ruta.to_str().unwrap()).unwrap();
    (dir, cx.new(|_| store))
}

// Comprobar en disco sin pasar por la caché ni crear una base si la ruta no existe.
fn monedas_en_disco(ruta: &Path) -> Vec<String> {
    let conn = Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut consulta = conn
        .prepare("SELECT codigo FROM monedas ORDER BY codigo")
        .unwrap();
    consulta
        .query_map([], |fila| fila.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[gpui_kit::test]
fn renombrar_activa_conserva_los_datos_y_persiste_la_nueva_ruta(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();
    let destino = dir.ruta_database("negocio");

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        assert_eq!(
            s.renombrar_base_datos(&origen, "negocio", cx).unwrap(),
            destino
        );
        assert!(s.es_base_datos_activa(&destino));
        s.crear_moneda("USD".into(), 2, cx).unwrap();
    });

    assert!(!origen.exists());
    assert_eq!(monedas_en_disco(&destino), ["COP", "USD"]);
    let config = Configuracion::cargar(&dir).unwrap();
    assert_eq!(config.base_datos_activa.as_deref(), Some("negocio.db"));
}

#[gpui_kit::test]
fn renombrar_revierte_y_reconecta_si_falla_guardar_configuracion(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();
    // El TOML ilegible impide persistir la selección sin depender de permisos del SO.
    fs::write(dir.archivo_config(), "[incompleto").unwrap();

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        assert!(s.renombrar_base_datos(&origen, "negocio", cx).is_err());
        assert!(s.es_base_datos_activa(&origen));
        s.crear_moneda("USD".into(), 2, cx).unwrap();
    });

    assert_eq!(monedas_en_disco(&origen), ["COP", "USD"]);
    assert!(!dir.ruta_database("negocio").exists());
    assert_eq!(
        fs::read_to_string(dir.archivo_config()).unwrap(),
        "[incompleto"
    );
}

#[gpui_kit::test]
fn renombrar_bloquea_escrituras_si_no_se_puede_restaurar_la_conexion(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();
    // Simular daño externo: ni el destino ni el original se podrán reabrir como SQLite.
    fs::write(&origen, b"archivo corrupto").unwrap();

    store.update(cx, |s, cx| {
        assert!(s.renombrar_base_datos(&origen, "negocio", cx).is_err());
        assert!(
            s.crear_moneda("USD".into(), 2, cx).is_err(),
            "No se debe confirmar una escritura en una base temporal"
        );
    });
    assert_eq!(fs::read(&origen).unwrap(), b"archivo corrupto");
}

#[gpui_kit::test]
fn crear_no_sobrescribe_una_base_existente_ni_cambia_la_activa(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let existente = dir.ruta_database("negocio");
    fs::write(&existente, b"contenido existente").unwrap();

    store.update(cx, |s, cx| {
        assert!(s.crear_base_datos("negocio", cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
    });
    assert_eq!(fs::read(existente).unwrap(), b"contenido existente");
}

#[gpui_kit::test]
fn crear_descarta_el_archivo_nuevo_si_falla_guardar_configuracion(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    fs::write(dir.archivo_config(), "[incompleto").unwrap();

    store.update(cx, |s, cx| {
        assert!(s.crear_base_datos("negocio", cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
        s.crear_moneda("COP".into(), 0, cx).unwrap();
    });
    assert!(!dir.ruta_database("negocio").exists());
    assert_eq!(monedas_en_disco(&dir.db_por_defecto()), ["COP"]);
}

#[gpui_kit::test]
fn activar_no_crea_una_base_que_ya_no_existe(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let ausente = dir.ruta_database("ausente");

    store.update(cx, |s, cx| {
        assert!(s.cambiar_base_datos(ausente.clone(), cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
    });
    assert!(!ausente.exists());
}

#[gpui_kit::test]
fn activar_rechaza_un_esquema_incompatible_sin_modificarlo(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let candidata = dir.ruta_database("incompatible");
    Connection::open(&candidata)
        .unwrap()
        .execute_batch("CREATE TABLE monedas (nombre TEXT);")
        .unwrap();
    let antes = fs::read(&candidata).unwrap();

    store.update(cx, |s, cx| {
        assert!(s.cambiar_base_datos(candidata.clone(), cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
    });
    assert!(
        fs::read(&candidata).unwrap() == antes,
        "Una activación fallida no debe alterar el esquema de la candidata"
    );
}

#[gpui_kit::test]
fn respaldar_inactiva_no_inicializa_el_esquema_en_el_original(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.ruta_database("externa");
    Connection::open(&origen)
        .unwrap()
        .execute_batch(
            "CREATE TABLE ejemplo (id INTEGER PRIMARY KEY); INSERT INTO ejemplo VALUES (7);",
        )
        .unwrap();
    let antes = fs::read(&origen).unwrap();

    let copia = store
        .update(cx, |s, cx| s.respaldar_base_datos(&origen, "respaldo", cx))
        .unwrap();

    assert!(
        fs::read(&origen).unwrap() == antes,
        "El respaldo modificó el archivo de origen"
    );
    let conn = Connection::open_with_flags(copia, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let id: i64 = conn
        .query_row("SELECT id FROM ejemplo", [], |fila| fila.get(0))
        .unwrap();
    assert_eq!(id, 7);
}

#[gpui_kit::test]
fn respaldar_inactiva_copia_la_base_elegida_sin_activarla(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        let activa = s.crear_base_datos("negocio", cx).unwrap();
        s.crear_moneda("USD".into(), 2, cx).unwrap();
        let copia = s.respaldar_base_datos(&origen, "respaldo", cx).unwrap();
        assert!(s.es_base_datos_activa(&activa));
        assert_eq!(monedas_en_disco(&copia), ["COP"]);
        assert_eq!(monedas_en_disco(&activa), ["USD"]);
    });
}

#[gpui_kit::test]
fn moneda_activa_prioriza_seleccion_y_preferencia_validas(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (_, store) = abrir_store(tmp.path(), cx);
    store.update(cx, |s, cx| {
        assert_eq!(s.moneda_activa(None), None);
        let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
        let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
        assert_eq!(s.moneda_activa(None), Some(&cop));
        s.config.formato.moneda_predeterminada = Some("USD".into());
        assert_eq!(s.moneda_activa(None), Some(&usd));
        assert_eq!(s.moneda_activa(Some("COP")), Some(&cop));
        assert_eq!(s.moneda_activa(Some("EUR")), Some(&usd));
        s.eliminar_moneda("USD", cx).unwrap();
        assert_eq!(s.moneda_activa(Some("USD")), Some(&cop));
    });
}

#[gpui_kit::test]
fn store_gestiona_presupuestos_copia_resumen_y_cambio_de_base(cx: &mut TestAppContext) {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, PeriodoMensual, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gfp_dominio::servicios::presupuesto_servicio::{
        ResultadoCopiaPresupuesto, SolicitudPresupuesto,
    };

    let tmp = tempdir().unwrap();
    let (_dir, store) = abrir_store(tmp.path(), cx);
    let nov = PeriodoMensual::nuevo(2026, 11).unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    store.update(cx, |s, cx| {
        let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
        let eur = s.crear_moneda("EUR".into(), 2, cx).unwrap();
        let salario = s
            .crear_categoria("Salario".into(), DireccionFlujo::Entrada, cx)
            .unwrap();
        let comida = s
            .crear_categoria("Alimentación".into(), DireccionFlujo::Salida, cx)
            .unwrap();

        let banco = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: usd.clone(),
                    saldo: 100_000,
                },
                cx,
            )
            .unwrap();

        // Definir presupuesto en noviembre (USD) y uno en EUR (sin cuentas)
        s.definir_presupuesto(
            SolicitudPresupuesto {
                periodo: nov,
                categoria_id: salario.id,
                codigo_moneda: "USD".into(),
                monto: 300_000,
            },
            cx,
        )
        .unwrap();
        s.definir_presupuesto(
            SolicitudPresupuesto {
                periodo: nov,
                categoria_id: comida.id,
                codigo_moneda: "USD".into(),
                monto: 50_000,
            },
            cx,
        )
        .unwrap();
        let p_eur = s
            .definir_presupuesto(
                SolicitudPresupuesto {
                    periodo: nov,
                    categoria_id: comida.id,
                    codigo_moneda: "EUR".into(),
                    monto: 40_000,
                },
                cx,
            )
            .unwrap();

        assert!(s.moneda_en_uso(&eur.codigo));
        assert!(s.tiene_presupuestos_en_periodo(nov, "USD"));
        assert!(!s.tiene_presupuestos_en_periodo(dic, "USD"));

        // Copiar noviembre -> diciembre y ajustar Alimentación en diciembre
        let copia = s.copiar_presupuesto_mes(nov, dic, "USD", cx).unwrap();
        assert_eq!(
            copia,
            ResultadoCopiaPresupuesto {
                copiados: 2,
                omitidos: 0,
            }
        );
        let p_dic_comida = s
            .presupuestos()
            .iter()
            .find(|p| p.periodo == dic && p.categoria_id == comida.id)
            .unwrap()
            .id;
        s.actualizar_presupuesto(p_dic_comida, 60_000, cx).unwrap();

        // Registrar un gasto completado y uno pendiente en diciembre
        s.registrar_movimiento(
            SolicitudMovimiento {
                cuenta_id: banco.id,
                categoria_id: Some(comida.id),
                fecha: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
                monto: Dinero {
                    monto: 45_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Mercado".into(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();
        s.registrar_movimiento(
            SolicitudMovimiento {
                cuenta_id: banco.id,
                categoria_id: Some(comida.id),
                fecha: NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
                monto: Dinero {
                    monto: 20_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Pendiente".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();

        let resumen = s.resumen_presupuesto_mensual(dic, &usd).unwrap();
        assert_eq!(resumen.ingresos.presupuestado, 300_000);
        assert_eq!(resumen.gastos.presupuestado, 60_000);
        assert_eq!(resumen.gastos.real, 45_000);
        assert_eq!(resumen.movimientos_pendientes_excluidos, 1);

        let hoy = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        let datos = s.datos_resumen(dic, hoy, &usd, 5).unwrap();
        let actual = &datos.financiero;
        assert_eq!(datos.presupuesto, Ok(resumen.clone()));
        assert_eq!(actual.movimientos_pendientes, 1);
        let previo = s.datos_resumen(nov, hoy, &usd, 5).unwrap().financiero;
        assert_eq!(actual.situacion.disponible, 55_000);
        assert_eq!(previo.situacion, actual.situacion);
        assert_eq!(actual.actividad().gastos, resumen.gastos.real);
        assert_eq!(actual.por_pagar, 20_000);
        assert_eq!(previo.actividad().gastos, 0);
        assert_eq!(
            s.datos_resumen(dic, hoy, &eur, 5)
                .unwrap()
                .financiero
                .actividad()
                .gastos,
            0
        );

        // Eliminar el presupuesto EUR libera la moneda
        s.eliminar_presupuesto(p_eur.id, cx).unwrap();
        assert!(!s.moneda_en_uso(&eur.codigo));

        // Al cambiar a una base nueva, presupuestos se reinicia limpio
        s.crear_base_datos("otra", cx).unwrap();
        assert!(s.presupuestos().is_empty());
    });
}

#[gpui_kit::test]
fn store_mantiene_indices_y_fronteras_coherentes_tras_mutaciones_y_cambio_de_base(
    cx: &mut TestAppContext,
) {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, Moneda, NaiveDate,
        NuevaCuenta, PeriodoMensual, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;

    let tmp = tempfile::tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let ruta = dir.ruta_database("coherencia.db");
    let config = Configuracion::cargar(&dir).unwrap();
    let store = AppStore::abrir(dir, config, ruta.to_string_lossy().to_string()).unwrap();
    let store = cx.new(|_| store);

    let cop = Moneda {
        codigo: "COP".into(),
        decimales: 0,
    };
    let usd = Moneda {
        codigo: "USD".into(),
        decimales: 2,
    };
    let f = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        s.crear_moneda("USD".into(), 2, cx).unwrap();

        let cta1 = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco A".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop.clone(),
                    saldo: 1_000_000,
                },
                cx,
            )
            .unwrap();
        let cta2 = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Efectivo B".into(),
                    tipo: TipoCuenta::Efectivo,
                    moneda: cop.clone(),
                    saldo: 200_000,
                },
                cx,
            )
            .unwrap();
        let cta_usd = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Cuenta USD".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: usd.clone(),
                    saldo: 50_000,
                },
                cx,
            )
            .unwrap();
        let cat = s
            .crear_categoria("Alimentación".into(), DireccionFlujo::Salida, cx)
            .unwrap();

        let mut registrar = |s: &mut AppStore, fecha, monto, moneda: &Moneda, cta, cat_id, desc: &str| {
            s.registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cta,
                    categoria_id: cat_id,
                    fecha,
                    monto: Dinero {
                        monto,
                        moneda: moneda.clone(),
                    },
                    transaccion: ClasificacionTransaccion::Gasto,
                    tipo: DireccionFlujo::Salida,
                    descripcion: desc.into(),
                    estado: EstadoTransaccion::Completado,
                    cuotas_totales: None,
                },
                cx,
            )
            .unwrap()
        };

        // Fronteras de año, febrero bisiesto y múltiples movimientos en el mismo día
        registrar(s, f(2023, 12, 31), 100, &cop, cta1.id, Some(cat.id), "Dic 31");
        registrar(s, f(2024, 1, 1), 200, &cop, cta1.id, Some(cat.id), "Ene 1");
        registrar(s, f(2024, 1, 31), 300, &cop, cta1.id, Some(cat.id), "Ene 31");
        registrar(s, f(2024, 2, 1), 400, &cop, cta1.id, Some(cat.id), "Feb 1");
        registrar(s, f(2024, 2, 29), 500, &cop, cta1.id, Some(cat.id), "Feb 29");
        let m1 = registrar(s, f(2024, 3, 1), 10, &cop, cta1.id, Some(cat.id), "Mar 1");
        let m2 = registrar(s, f(2024, 3, 15), 20, &cop, cta1.id, Some(cat.id), "Mar 15 a");
        let m3 = registrar(s, f(2024, 3, 15), 30, &cop, cta1.id, Some(cat.id), "Mar 15 b");
        let m4 = registrar(s, f(2024, 3, 20), 40, &cop, cta1.id, Some(cat.id), "Mar 20");
        let m5 = registrar(s, f(2024, 3, 25), 50, &cop, cta1.id, Some(cat.id), "Mar 25");
        let m6 = registrar(s, f(2024, 3, 31), 60, &cop, cta1.id, Some(cat.id), "Mar 31");
        registrar(s, f(2024, 3, 31), 999, &usd, cta_usd.id, Some(cat.id), "Mar 31 USD");
        registrar(s, f(2024, 4, 1), 700, &cop, cta1.id, Some(cat.id), "Abr 1");

        // Febrero bisiesto: solo 2024-02-01 y 2024-02-29
        let feb = PeriodoMensual::nuevo(2024, 2).unwrap();
        assert_eq!(s.movimientos_del_periodo(feb).len(), 2);
        let pres_feb = s.resumen_presupuesto_mensual(feb, &cop).unwrap();
        assert_eq!(pres_feb.gastos.real, 900);

        // Marzo: gasto 210 COP, histórico de 6 meses incluye dic 2023 y feb 2024, excluye abr 2024
        let mar = PeriodoMensual::nuevo(2024, 3).unwrap();
        let res_mar = s.datos_resumen(mar, f(2024, 4, 10), &cop, 5).unwrap();
        assert_eq!(res_mar.financiero.actividad().gastos, 210);
        assert_eq!(res_mar.financiero.historico[2].gastos, 100); // dic 2023
        assert_eq!(res_mar.financiero.historico[3].gastos, 500); // ene 2024
        assert_eq!(res_mar.financiero.historico[4].gastos, 900); // feb 2024
        // Recientes de marzo COP: 5 más recientes ordenados descendentemente por (fecha, id), sin USD
        let recientes_ids: Vec<_> = res_mar.recientes.iter().map(|m| m.id).collect();
        assert_eq!(recientes_ids, vec![m6.id, m5.id, m4.id, m3.id, m2.id]);

        // Nombres tras renombrar cuenta y categoría
        assert_eq!(s.nombre_cuenta(cta1.id), "Banco A");
        assert_eq!(s.categoria_movimiento(&m1), "Alimentación");
        s.actualizar_cuenta(cta1.id, "Banco Renombrado".into(), TipoCuenta::Banco, cx)
            .unwrap();
        s.actualizar_categoria(cat.id, "Comida".into(), DireccionFlujo::Salida, cx)
            .unwrap();
        assert_eq!(s.nombre_cuenta(cta1.id), "Banco Renombrado");
        assert_eq!(s.categoria_movimiento(&m1), "Comida");

        // Transferencia, edición, eliminación y recarga mantienen índices y totales al día
        s.transferir(
            SolicitudTransferencia {
                origen_id: cta1.id,
                destino_id: cta2.id,
                fecha: f(2024, 3, 28),
                monto: 1_000,
                descripcion: "Ahorro".into(),
                deuda_id: None,
            },
            cx,
        )
        .unwrap();
        s.actualizar_movimiento(
            m6.id,
            SolicitudMovimiento {
                cuenta_id: cta1.id,
                categoria_id: Some(cat.id),
                fecha: f(2024, 3, 31),
                monto: Dinero {
                    monto: 80,
                    moneda: cop.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Mar 31 editado".into(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();
        s.eliminar_movimiento(m1.id, cx).unwrap();
        s.recargar(cx);

        let res_mar_post = s.datos_resumen(mar, f(2024, 4, 10), &cop, 5).unwrap();
        // 210 - 10 (m1 eliminado) + 20 (m6 60->80) = 220 (transferencia no cuenta como gasto)
        assert_eq!(res_mar_post.financiero.actividad().gastos, 220);

        // Cambiar de base con IDs coincidentes no arrastra nombres ni movimientos previos
        s.crear_base_datos("segunda", cx).unwrap();
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        let cta_otra = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Caja Nueva".into(),
                    tipo: TipoCuenta::Efectivo,
                    moneda: cop.clone(),
                    saldo: 50,
                },
                cx,
            )
            .unwrap();
        assert_eq!(cta_otra.id, cta1.id);
        assert_eq!(s.nombre_cuenta(cta_otra.id), "Caja Nueva");
        assert!(s.movimientos().is_empty());
    });
}

/// Medición reproducible de rendimiento del store (SQLite, cálculo y búsquedas) con datos sintéticos.
/// Ejecutar con: `cargo test --release --locked -p gfp-ui store::tests::medir_rendimiento_store -- --ignored --nocapture`
#[gpui_kit::test]
#[ignore]
fn medir_rendimiento_store(cx: &mut TestAppContext) {
    use std::time::Instant;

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

#[test]
fn resumen_error_seguro_oculta_montos_y_saldos_en_logs() {
    use gfp_dominio::entidades::CuentaId;
    use gfp_dominio::errores::ErrorFinanzas;

    let saldo = ErrorFinanzas::SaldoInsuficiente {
        cuenta_id: CuentaId(7),
        saldo_actual: 123_456,
        monto_requerido: 987_654,
    };
    let texto_saldo = super::resumen_error_seguro(&saldo);
    assert!(texto_saldo.contains("7"));
    assert!(!texto_saldo.contains("123456"));
    assert!(!texto_saldo.contains("987654"));

    let monto = ErrorFinanzas::MontoInvalido(-55_555);
    let texto_monto = super::resumen_error_seguro(&monto);
    assert!(!texto_monto.contains("55555"));
}

#[gpui_kit::test]
fn actualizar_preferencias_omite_no_op_persiste_cambios_y_protege_ante_error(
    cx: &mut TestAppContext,
) {
    use gfp_config::{DiasRetencion, FormatoNumero, NivelLog};
    use std::sync::{Arc, Mutex};

    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let config = Configuracion::cargar(&dir).unwrap();
    let ruta = dir.db_por_defecto();

    let recargados: Arc<Mutex<Vec<NivelLog>>> = Arc::new(Mutex::new(Vec::new()));
    let capturador = Arc::clone(&recargados);
    let store = AppStore::abrir(dir.clone(), config, ruta.to_str().unwrap())
        .unwrap()
        .con_recargador_log(Some(Arc::new(move |nivel| {
            capturador.lock().unwrap().push(nivel);
        })));
    let store = cx.new(|_| store);

    // Un cambio sin diferencias reales devuelve Ok(false) y no dispara recarga.
    let noop = store.update(cx, |s, cx| s.actualizar_preferencias(|_| {}, cx));
    assert_eq!(noop, Ok(false));
    assert!(recargados.lock().unwrap().is_empty());

    // Cambiar apariencia, formato y opciones de archivo de registro sin variar el nivel
    // persiste de inmediato sin recargar el filtro de log.
    let cambio_sin_nivel = store.update(cx, |s, cx| {
        s.actualizar_preferencias(
            |c| {
                c.formato.formato_numero = FormatoNumero::PuntoDecimal;
                c.apariencia.tema = "Neon".into();
                c.registro.archivo_habilitado = false;
                c.registro.dias_retencion = DiasRetencion::nuevo(30);
            },
            cx,
        )
    });
    assert_eq!(cambio_sin_nivel, Ok(true));
    assert!(recargados.lock().unwrap().is_empty());
    let en_disco = Configuracion::cargar(&dir).unwrap();
    assert_eq!(en_disco.formato.formato_numero, FormatoNumero::PuntoDecimal);
    assert_eq!(en_disco.apariencia.tema, "Neon");
    assert!(!en_disco.registro.archivo_habilitado);
    assert_eq!(en_disco.registro.dias_retencion, DiasRetencion::nuevo(30));
    assert_eq!(
        store.read_with(cx, |s, _| s.configuracion().formato.formato_numero),
        FormatoNumero::PuntoDecimal
    );
    assert_eq!(
        store.read_with(cx, |s, _| s.configuracion().apariencia.tema.clone()),
        "Neon"
    );

    // Cambiar el nivel de registro persiste y recarga el filtro en caliente.
    let cambio_log = store.update(cx, |s, cx| {
        s.actualizar_preferencias(
            |c| {
                c.registro.nivel = NivelLog::Debug;
                c.registro.archivo_habilitado = true;
                c.registro.dias_retencion = DiasRetencion::nuevo(7);
            },
            cx,
        )
    });
    assert_eq!(cambio_log, Ok(true));
    assert_eq!(*recargados.lock().unwrap(), vec![NivelLog::Debug]);
    let en_disco = Configuracion::cargar(&dir).unwrap();
    assert_eq!(en_disco.registro.nivel, NivelLog::Debug);
    assert!(en_disco.registro.archivo_habilitado);
    assert_eq!(en_disco.registro.dias_retencion, DiasRetencion::nuevo(7));

    // Con config.toml corrupto, un no-op no toca disco ni devuelve error.
    fs::write(dir.archivo_config(), "[invalido").unwrap();
    let noop_corrupto = store.update(cx, |s, cx| s.actualizar_preferencias(|_| {}, cx));
    assert_eq!(noop_corrupto, Ok(false));
    assert_eq!(*recargados.lock().unwrap(), vec![NivelLog::Debug]);

    // Con config.toml corrupto, un cambio real falla sin mutar memoria ni recargar log.
    let fallo = store.update(cx, |s, cx| {
        s.actualizar_preferencias(
            |c| {
                c.formato.formato_numero = FormatoNumero::ComaDecimal;
                c.registro.nivel = NivelLog::Trace;
            },
            cx,
        )
    });
    assert!(fallo.is_err());
    assert_eq!(*recargados.lock().unwrap(), vec![NivelLog::Debug]);
    assert_eq!(
        store.read_with(cx, |s, _| s.configuracion().formato.formato_numero),
        FormatoNumero::PuntoDecimal
    );
    assert_eq!(
        store.read_with(cx, |s, _| s.configuracion().registro.nivel),
        NivelLog::Debug
    );
    assert_eq!(fs::read_to_string(dir.archivo_config()).unwrap(), "[invalido");
}

#[gpui_kit::test]
fn store_gestiona_deudas_en_cuotas_y_resumen_mas_alla_de_seis_meses(cx: &mut TestAppContext) {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, PeriodoMensual, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;

    let f = |a, m, d| NaiveDate::from_ymd_opt(a, m, d).unwrap();

    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let config = Configuracion::cargar(&dir).unwrap();
    let store = AppStore::abrir(dir, config, ":memory:").unwrap();
    let store = cx.new(|_| store);

    let (cop, banco_id, visa_id, deuda_id, pago_salida_id, pago_entrada_id) =
        store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let banco = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Banco".into(),
                        tipo: TipoCuenta::Banco,
                        moneda: cop.clone(),
                        saldo: 2_000_000,
                    },
                    cx,
                )
                .unwrap();
            let visa = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Visa".into(),
                        tipo: TipoCuenta::TarjetaCredito,
                        moneda: cop.clone(),
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            let deuda = s
                .registrar_movimiento(
                    SolicitudMovimiento {
                        cuenta_id: visa.id,
                        categoria_id: None,
                        fecha: f(2026, 1, 15),
                        monto: Dinero {
                            monto: 1_200_000,
                            moneda: cop.clone(),
                        },
                        transaccion: ClasificacionTransaccion::Gasto,
                        tipo: DireccionFlujo::Salida,
                        descripcion: "Televisor".into(),
                        estado: EstadoTransaccion::Pendiente,
                        cuotas_totales: Some(12),
                    },
                    cx,
                )
                .unwrap();
            let (sal, ent) = s
                .transferir(
                    SolicitudTransferencia {
                        origen_id: banco.id,
                        destino_id: visa.id,
                        fecha: f(2026, 2, 10),
                        monto: 300_000,
                        descripcion: "Cuota 1".into(),
                        deuda_id: Some(deuda.id),
                    },
                    cx,
                )
                .unwrap();
            (cop, banco.id, visa.id, deuda.id, sal.id, ent.id)
        });

    store.read_with(cx, |s, _| {
        let deuda = s.movimiento(deuda_id).unwrap();
        let prog = s.progreso_deuda(deuda).unwrap();
        assert_eq!(prog.monto_pagado, 300_000);
        assert_eq!(prog.saldo_pendiente, 900_000);
        assert_eq!(prog.cuotas_pagadas, 1);
        assert_eq!(prog.cuotas_totales, Some(12));

        // Ambos lados de la transferencia reconocen la deuda vinculada
        assert_eq!(
            s.deuda_vinculada_de(s.movimiento(pago_salida_id).unwrap())
                .map(|d| d.id),
            Some(deuda_id)
        );
        assert_eq!(
            s.deuda_vinculada_de(s.movimiento(pago_entrada_id).unwrap())
                .map(|d| d.id),
            Some(deuda_id)
        );

        // Solo las tarjetas listan deudas pendientes
        assert_eq!(s.deudas_pendientes_tarjeta(visa_id).len(), 1);
        assert!(s.deudas_pendientes_tarjeta(banco_id).is_empty());

        // Mes 10 (octubre 2026, fuera de la ventana de 6 meses desde enero) sigue mostrando los 900.000 pendientes
        let oct = PeriodoMensual::nuevo(2026, 10).unwrap();
        let datos = s.datos_resumen(oct, f(2026, 10, 20), &cop, 5).unwrap();
        assert_eq!(datos.financiero.situacion.deudas, 900_000);
        assert_eq!(datos.financiero.por_pagar, 900_000);
        assert_eq!(datos.financiero.movimientos_pendientes, 1);

        let pres = s.resumen_presupuesto_mensual(oct, &cop).unwrap();
        assert_eq!(pres.movimientos_pendientes_excluidos, 1);
    });
}

#[test]
fn nombre_base_datos_extrae_nombre_legible_para_cada_caso() {
    use super::bases_de_datos::nombre_base_datos;

    assert_eq!(
        nombre_base_datos("/home/user/.local/share/gfp/databases/principal.db"),
        "principal"
    );
    assert_eq!(
        nombre_base_datos(".gfp-dev/databases/negocio.DB"),
        "negocio"
    );
    assert_eq!(nombre_base_datos("personal.db"), "personal");
    assert_eq!(
        nombre_base_datos("/tmp/finanzas.sqlite"),
        "finanzas.sqlite"
    );
    assert_eq!(nombre_base_datos(":memory:"), "Memoria");
    assert_eq!(nombre_base_datos(":MEMORY:"), "Memoria");
    assert_eq!(nombre_base_datos("   "), "");
    assert_eq!(nombre_base_datos(""), "");
}

#[gpui_kit::test]
fn nombre_db_en_store_se_actualiza_al_crear_renombrar_y_cambiar(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let ruta_principal = dir.db_por_defecto();

    store.read_with(cx, |s, _| {
        assert_eq!(s.nombre_db(), "principal");
    });

    let ruta_negocio = store
        .update(cx, |s, cx| {
            let ruta = s.crear_base_datos("negocio", cx).unwrap();
            assert_eq!(s.nombre_db(), "negocio");
            ruta
        });

    store.update(cx, |s, cx| {
        s.renombrar_base_datos(&ruta_negocio, "empresa", cx).unwrap();
        assert_eq!(s.nombre_db(), "empresa");
    });

    store.update(cx, |s, cx| {
        s.cambiar_base_datos(ruta_principal, cx).unwrap();
        assert_eq!(s.nombre_db(), "principal");
    });
}

#[gpui_kit::test]
fn store_consulta_movimientos_entre_fechas_y_existencia_de_categorias(cx: &mut TestAppContext) {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;

    let tmp = tempdir().unwrap();
    let (_dir, store) = abrir_store(tmp.path(), cx);
    let f = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();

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
        let cat_a = s
            .crear_categoria("Comida".into(), DireccionFlujo::Salida, cx)
            .unwrap();
        let cat_b = s
            .crear_categoria("Ocio".into(), DireccionFlujo::Salida, cx)
            .unwrap();

        assert!(s.existe_categoria(cat_a.id));
        assert!(s.existe_categoria(cat_b.id));
        s.eliminar_categoria(cat_b.id, cx).unwrap();
        assert!(!s.existe_categoria(cat_b.id));
        assert!(s.movimientos_entre_fechas(None, None).is_empty());

        for fecha in [f(2026, 1, 5), f(2026, 1, 10), f(2026, 1, 10), f(2026, 2, 1)] {
            s.registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cta.id,
                    categoria_id: Some(cat_a.id),
                    fecha,
                    monto: Dinero {
                        monto: 1_000,
                        moneda: cop.clone(),
                    },
                    transaccion: ClasificacionTransaccion::Gasto,
                    tipo: DireccionFlujo::Salida,
                    descripcion: String::new(),
                    estado: EstadoTransaccion::Completado,
                    cuotas_totales: None,
                },
                cx,
            )
            .unwrap();
        }

        assert_eq!(s.movimientos_entre_fechas(None, None).len(), 4);
        assert_eq!(
            s.movimientos_entre_fechas(Some(f(2026, 1, 10)), Some(f(2026, 1, 10)))
                .len(),
            2
        );
        assert_eq!(
            s.movimientos_entre_fechas(Some(f(2026, 1, 10)), None).len(),
            3
        );
        assert_eq!(
            s.movimientos_entre_fechas(None, Some(f(2026, 1, 10))).len(),
            3
        );
        assert_eq!(
            s.movimientos_entre_fechas(Some(f(2026, 2, 1)), Some(f(2026, 1, 10)))
                .len(),
            0
        );
    });
}
