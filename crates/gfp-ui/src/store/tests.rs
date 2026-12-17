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
        let combinado = s.resumen_con_presupuesto(dic, hoy, &usd).unwrap();
        let actual = &combinado.financiero;
        assert_eq!(combinado.presupuesto, Ok(resumen.clone()));
        assert_eq!(actual.movimientos_pendientes, 1);
        let previo = s.resumen_con_presupuesto(nov, hoy, &usd).unwrap().financiero;
        assert_eq!(actual.situacion.disponible, 55_000);
        assert_eq!(previo.situacion, actual.situacion);
        assert_eq!(actual.actividad().gastos, resumen.gastos.real);
        assert_eq!(actual.por_pagar, 20_000);
        assert_eq!(previo.actividad().gastos, 0);
        assert_eq!(
            s.resumen_con_presupuesto(dic, hoy, &eur)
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
