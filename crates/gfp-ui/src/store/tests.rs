use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use gfp_config::{Configuracion, DiasRetencion, DirectorioApp, FormatoNumero, NivelLog};
use gfp_dominio::entidades::{
    ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, Moneda, NaiveDate,
    NuevaCuenta, PeriodoMensual, TipoCuenta,
};
use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;
use gfp_dominio::servicios::transferencia_servicio::SolicitudTransferencia;
use gpui_kit::{AppContext, TestAppContext};
use rusqlite::{Connection, OpenFlags};
use tempfile::tempdir;

use super::AppStore;
use crate::test_support::{abrir_store_en_disco, abrir_store_en_memoria};

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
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

// ---------------------------------------------------------------------------
// Gestión de bases de datos
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn ciclo_base_datos_activa_crea_renombra_cambia_y_persiste_config(cx: &mut TestAppContext) {
    let (_tmp, dir, store) = abrir_store_en_disco(cx);
    let origen = dir.db_por_defecto();
    let destino = dir.ruta_database("negocio");

    store.update(cx, |s, cx| {
        assert_eq!(s.nombre_db(), "principal");
        s.crear_moneda("COP".into(), 0, cx).unwrap();

        assert_eq!(
            s.renombrar_base_datos(&origen, "negocio", cx).unwrap(),
            destino
        );
        assert!(s.es_base_datos_activa(&destino));
        assert_eq!(s.nombre_db(), "negocio");
        s.crear_moneda("USD".into(), 2, cx).unwrap();
    });

    assert!(!origen.exists());
    assert_eq!(monedas_en_disco(&destino), ["COP", "USD"]);
    assert_eq!(
        Configuracion::cargar(&dir)
            .unwrap()
            .base_datos_activa
            .as_deref(),
        Some("negocio.db")
    );

    store.update(cx, |s, cx| {
        let secundaria = s.crear_base_datos("personal", cx).unwrap();
        assert!(s.es_base_datos_activa(&secundaria));
        assert_eq!(s.nombre_db(), "personal");
        assert!(s.monedas().is_empty());

        s.cambiar_base_datos(destino.clone(), cx).unwrap();
        assert!(s.es_base_datos_activa(&destino));
        assert_eq!(s.nombre_db(), "negocio");
        assert_eq!(s.monedas().len(), 2);
    });
}

#[gpui_kit::test]
fn renombrar_revierte_y_reconecta_si_falla_guardar_configuracion(cx: &mut TestAppContext) {
    let (_tmp, dir, store) = abrir_store_en_disco(cx);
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
    let (_tmp, dir, store) = abrir_store_en_disco(cx);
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
fn crear_descarta_el_archivo_nuevo_si_falla_guardar_configuracion(cx: &mut TestAppContext) {
    let (_tmp, dir, store) = abrir_store_en_disco(cx);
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
fn errores_al_crear_o_cambiar_base_mantienen_activa_la_actual(cx: &mut TestAppContext) {
    let (_tmp, dir, store) = abrir_store_en_disco(cx);
    let activa = dir.db_por_defecto();

    let existente = dir.ruta_database("negocio");
    fs::write(&existente, b"contenido existente").unwrap();

    let ausente = dir.ruta_database("ausente");

    let incompatible = dir.ruta_database("incompatible");
    Connection::open(&incompatible)
        .unwrap()
        .execute_batch("CREATE TABLE monedas (nombre TEXT);")
        .unwrap();

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();

        assert!(s.crear_base_datos("negocio", cx).is_err());
        assert!(s.cambiar_base_datos(ausente, cx).is_err());
        assert!(s.cambiar_base_datos(incompatible, cx).is_err());

        assert!(s.es_base_datos_activa(&activa));
        assert_eq!(s.nombre_db(), "principal");
        assert_eq!(s.monedas().len(), 1);
    });
}

#[gpui_kit::test]
fn respaldar_inactiva_copia_la_base_elegida_sin_activarla(cx: &mut TestAppContext) {
    let (_tmp, dir, store) = abrir_store_en_disco(cx);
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

// ---------------------------------------------------------------------------
// Preferencias y moneda activa
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn moneda_activa_prioriza_seleccion_y_preferencia_validas(cx: &mut TestAppContext) {
    let (_tmp, store) = abrir_store_en_memoria(cx);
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
fn actualizar_preferencias_omite_no_op_persiste_cambios_y_protege_ante_error(
    cx: &mut TestAppContext,
) {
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

    // Cambiar apariencia, formato y archivo de registro sin variar el nivel persiste sin recargar log.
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
    assert_eq!(Configuracion::cargar(&dir).unwrap().registro.nivel, NivelLog::Debug);

    // Con config.toml corrupto, un no-op no toca disco; un cambio real falla sin mutar memoria ni recargar log.
    fs::write(dir.archivo_config(), "[invalido").unwrap();
    assert_eq!(
        store.update(cx, |s, cx| s.actualizar_preferencias(|_| {}, cx)),
        Ok(false)
    );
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
    store.read_with(cx, |s, _| {
        assert_eq!(s.configuracion().formato.formato_numero, FormatoNumero::PuntoDecimal);
        assert_eq!(s.configuracion().registro.nivel, NivelLog::Debug);
    });
    assert_eq!(fs::read_to_string(dir.archivo_config()).unwrap(), "[invalido");
}

// ---------------------------------------------------------------------------
// Caché, índices y consultas de AppStore
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn store_actualiza_cache_de_presupuestos_uso_de_moneda_y_cambio_de_base(
    cx: &mut TestAppContext,
) {
    let (_tmp, _dir, store) = abrir_store_en_disco(cx);
    let nov = PeriodoMensual::nuevo(2026, 11).unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    store.update(cx, |s, cx| {
        let usd = s.crear_moneda("USD".into(), 2, cx).unwrap();
        let eur = s.crear_moneda("EUR".into(), 2, cx).unwrap();
        let comida = s
            .crear_categoria("Alimentación".into(), DireccionFlujo::Salida, cx)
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

        // Copiar y actualizar refrescan la caché de presupuestos y las consultas de resumen.
        s.copiar_presupuesto_mes(nov, dic, "USD", cx).unwrap();
        assert!(s.tiene_presupuestos_en_periodo(dic, "USD"));
        let p_dic = s
            .presupuestos()
            .iter()
            .find(|p| p.periodo == dic && p.categoria_id == comida.id)
            .unwrap()
            .id;
        s.actualizar_presupuesto(p_dic, 60_000, cx).unwrap();

        let resumen = s.resumen_presupuesto_mensual(dic, &usd).unwrap();
        assert_eq!(resumen.gastos.presupuestado, 60_000);
        let datos = s.datos_resumen(dic, fecha(2026, 12, 10), &usd, 5).unwrap();
        assert_eq!(datos.presupuesto, Ok(resumen));

        // Eliminar el presupuesto en EUR libera el uso de esa moneda.
        s.eliminar_presupuesto(p_eur.id, cx).unwrap();
        assert!(!s.moneda_en_uso(&eur.codigo));

        // Cambiar a una base nueva limpia la caché de presupuestos.
        s.crear_base_datos("otra", cx).unwrap();
        assert!(s.presupuestos().is_empty());
    });
}

#[gpui_kit::test]
fn store_indexa_movimientos_por_periodo_y_ordena_recientes(cx: &mut TestAppContext) {
    let (_tmp, store) = abrir_store_en_memoria(cx);
    let cop = Moneda {
        codigo: "COP".into(),
        decimales: 0,
    };
    let usd = Moneda {
        codigo: "USD".into(),
        decimales: 2,
    };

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

        let registrar =
            |s: &mut AppStore, cx: &mut gpui_kit::Context<AppStore>, f, monto, moneda: &Moneda, cta| {
                s.registrar_movimiento(
                    SolicitudMovimiento {
                        cuenta_id: cta,
                        categoria_id: Some(cat.id),
                        fecha: f,
                        monto: Dinero {
                            monto,
                            moneda: moneda.clone(),
                        },
                        transaccion: ClasificacionTransaccion::Gasto,
                        tipo: DireccionFlujo::Salida,
                        descripcion: String::new(),
                        estado: EstadoTransaccion::Completado,
                        cuotas_totales: None,
                    },
                    cx,
                )
                .unwrap()
            };

        // Fronteras de año, febrero bisiesto y múltiples movimientos en el mismo día.
        registrar(s, cx, fecha(2023, 12, 31), 100, &cop, cta1.id);
        registrar(s, cx, fecha(2024, 1, 1), 200, &cop, cta1.id);
        registrar(s, cx, fecha(2024, 2, 1), 400, &cop, cta1.id);
        registrar(s, cx, fecha(2024, 2, 29), 500, &cop, cta1.id);
        registrar(s, cx, fecha(2024, 3, 1), 10, &cop, cta1.id);
        let m2 = registrar(s, cx, fecha(2024, 3, 15), 20, &cop, cta1.id);
        let m3 = registrar(s, cx, fecha(2024, 3, 15), 30, &cop, cta1.id);
        let m4 = registrar(s, cx, fecha(2024, 3, 20), 40, &cop, cta1.id);
        let m5 = registrar(s, cx, fecha(2024, 3, 25), 50, &cop, cta1.id);
        let m6 = registrar(s, cx, fecha(2024, 3, 31), 60, &cop, cta1.id);
        registrar(s, cx, fecha(2024, 3, 31), 999, &usd, cta_usd.id);
        registrar(s, cx, fecha(2024, 4, 1), 700, &cop, cta1.id);

        // Búsqueda binaria por período en febrero bisiesto.
        let feb = PeriodoMensual::nuevo(2024, 2).unwrap();
        assert_eq!(s.movimientos_del_periodo(feb).len(), 2);

        // Recientes de marzo COP: los 5 más recientes ordenados descendentemente por (fecha, id), sin USD.
        let mar = PeriodoMensual::nuevo(2024, 3).unwrap();
        let res_mar = s.datos_resumen(mar, fecha(2024, 4, 10), &cop, 5).unwrap();
        let recientes_ids: Vec<_> = res_mar.recientes.iter().map(|m| m.id).collect();
        assert_eq!(recientes_ids, vec![m6.id, m5.id, m4.id, m3.id, m2.id]);
    });
}

#[gpui_kit::test]
fn store_refresca_nombres_y_cache_tras_mutaciones_y_cambio_de_base(cx: &mut TestAppContext) {
    let (_tmp, _dir, store) = abrir_store_en_disco(cx);
    let cop = Moneda {
        codigo: "COP".into(),
        decimales: 0,
    };

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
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
        let cat = s
            .crear_categoria("Alimentación".into(), DireccionFlujo::Salida, cx)
            .unwrap();

        let m1 = s
            .registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cta1.id,
                    categoria_id: Some(cat.id),
                    fecha: fecha(2024, 3, 1),
                    monto: Dinero {
                        monto: 10,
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
        let m2 = s
            .registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cta1.id,
                    categoria_id: Some(cat.id),
                    fecha: fecha(2024, 3, 31),
                    monto: Dinero {
                        monto: 60,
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

        // Los mapas de nombres se refrescan al renombrar cuenta y categoría.
        assert_eq!(s.nombre_cuenta(cta1.id), "Banco A");
        assert_eq!(s.categoria_movimiento(&m1), "Alimentación");
        s.actualizar_cuenta(cta1.id, "Banco Renombrado".into(), TipoCuenta::Banco, cx)
            .unwrap();
        s.actualizar_categoria(cat.id, "Comida".into(), DireccionFlujo::Salida, cx)
            .unwrap();
        assert_eq!(s.nombre_cuenta(cta1.id), "Banco Renombrado");
        assert_eq!(s.categoria_movimiento(&m1), "Comida");

        // Edición, eliminación y recarga mantienen coherente la caché de movimientos.
        s.actualizar_movimiento(
            m2.id,
            SolicitudMovimiento {
                cuenta_id: cta1.id,
                categoria_id: Some(cat.id),
                fecha: fecha(2024, 3, 31),
                monto: Dinero {
                    monto: 80,
                    moneda: cop.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Editado".into(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
            cx,
        )
        .unwrap();
        s.eliminar_movimiento(m1.id, cx).unwrap();
        s.recargar(cx);
        assert!(s.movimiento(m1.id).is_none());
        assert_eq!(s.movimiento(m2.id).unwrap().monto.monto, 80);

        // Cambiar de base con IDs coincidentes no arrastra nombres ni movimientos previos.
        s.crear_base_datos("segunda", cx).unwrap();
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        let cta_otra = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "Caja Nueva".into(),
                    tipo: TipoCuenta::Efectivo,
                    moneda: cop,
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

#[gpui_kit::test]
fn store_consulta_movimientos_entre_fechas_y_existencia_de_categorias(cx: &mut TestAppContext) {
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

        for f in [
            fecha(2026, 1, 5),
            fecha(2026, 1, 10),
            fecha(2026, 1, 10),
            fecha(2026, 2, 1),
        ] {
            s.registrar_movimiento(
                SolicitudMovimiento {
                    cuenta_id: cta.id,
                    categoria_id: Some(cat_a.id),
                    fecha: f,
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
            s.movimientos_entre_fechas(Some(fecha(2026, 1, 10)), Some(fecha(2026, 1, 10)))
                .len(),
            2
        );
        assert_eq!(
            s.movimientos_entre_fechas(Some(fecha(2026, 1, 10)), None)
                .len(),
            3
        );
        assert_eq!(
            s.movimientos_entre_fechas(None, Some(fecha(2026, 1, 10)))
                .len(),
            3
        );
        assert_eq!(
            s.movimientos_entre_fechas(Some(fecha(2026, 2, 1)), Some(fecha(2026, 1, 10)))
                .len(),
            0
        );
    });
}

#[gpui_kit::test]
fn store_indexa_deudas_en_cuotas_y_las_incluye_en_resumen_mas_alla_de_seis_meses(
    cx: &mut TestAppContext,
) {
    let (_tmp, store) = abrir_store_en_memoria(cx);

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
                        fecha: fecha(2026, 1, 15),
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
                        fecha: fecha(2026, 2, 10),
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
        // Índice de pagos vinculados y resolución desde ambos lados de la transferencia.
        let deuda = s.movimiento(deuda_id).unwrap();
        assert_eq!(s.progreso_deuda(deuda).unwrap().saldo_pendiente, 900_000);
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

        // Solo las tarjetas listan deudas pendientes.
        assert_eq!(s.deudas_pendientes_tarjeta(visa_id).len(), 1);
        assert!(s.deudas_pendientes_tarjeta(banco_id).is_empty());

        // Mes 10 (fuera de la ventana de 6 meses desde enero): `movimientos_para_resumen` incluye la deuda y su pago.
        let oct = PeriodoMensual::nuevo(2026, 10).unwrap();
        let datos = s
            .datos_resumen(oct, fecha(2026, 10, 20), &cop, 5)
            .unwrap();
        assert_eq!(datos.financiero.por_pagar, 900_000);
        assert_eq!(datos.financiero.movimientos_pendientes, 1);

        let pres = s.resumen_presupuesto_mensual(oct, &cop).unwrap();
        assert_eq!(pres.movimientos_pendientes_excluidos, 1);
    });
}

#[gpui_kit::test]
fn store_actualiza_disponibilidad_inversion_y_pagos_al_mutar_cuentas(cx: &mut TestAppContext) {
    use super::cuentas::DisponibilidadInversion;

    let (_tmp, store) = abrir_store_en_memoria(cx);

    // Base vacía -> sin inversión ni transferencias.
    store.read_with(cx, |s, _| {
        assert!(!s.puede_transferir());
        assert_eq!(
            s.disponibilidad_inversion(),
            DisponibilidadInversion::SinCuentasInversion
        );
    });

    // Crear tarjeta + inversión -> sin contraparte líquida ni cuenta operativa para pagar deuda.
    let (cop, visa_id, fondo) = store.update(cx, |s, cx| {
        let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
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
        let fondo = s
            .crear_cuenta(
                NuevaCuenta {
                    nombre: "ETF COP".into(),
                    tipo: TipoCuenta::Inversion,
                    moneda: cop.clone(),
                    saldo: 0,
                },
                cx,
            )
            .unwrap();
        (cop, visa.id, fondo)
    });

    store.read_with(cx, |s, _| {
        assert_eq!(
            s.disponibilidad_inversion(),
            DisponibilidadInversion::SinContraparteLiquida
        );
        assert!(!s.tiene_cuenta_operativa_para_pago(visa_id, &cop));
    });

    // Añadir cuenta líquida refresca el índice en caché y habilita todas las operaciones.
    let banco_id = store.update(cx, |s, cx| {
        s.crear_cuenta(
            NuevaCuenta {
                nombre: "Banco".into(),
                tipo: TipoCuenta::Banco,
                moneda: cop.clone(),
                saldo: 500_000,
            },
            cx,
        )
        .unwrap()
        .id
    });

    store.read_with(cx, |s, _| {
        assert!(s.puede_transferir());
        assert_eq!(
            s.disponibilidad_inversion(),
            DisponibilidadInversion::Disponible
        );
        assert!(s.puede_operar_cuenta_inversion(&fondo));
        assert!(s.tiene_cuenta_operativa_para_pago(visa_id, &cop));
    });

    // Eliminar la cuenta líquida y cambiar de base revierten la caché del resumen de cuentas.
    store.update(cx, |s, cx| {
        s.eliminar_cuenta(banco_id, cx).unwrap();
    });
    store.read_with(cx, |s, _| {
        assert_eq!(
            s.disponibilidad_inversion(),
            DisponibilidadInversion::SinContraparteLiquida
        );
        assert!(!s.tiene_cuenta_operativa_para_pago(visa_id, &cop));
    });

    store.update(cx, |s, cx| {
        s.crear_base_datos("vacia", cx).unwrap();
    });
    store.read_with(cx, |s, _| {
        assert_eq!(
            s.disponibilidad_inversion(),
            DisponibilidadInversion::SinCuentasInversion
        );
    });
}
