use gfp_db::BaseDatosSqlite;
use gfp_dominio::entidades::{
    ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo, EstadoEjecucionPresupuesto,
    EstadoTransaccion, Moneda, NaiveDate, NuevaCategoria, NuevaCuenta, PeriodoMensual, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};
use gfp_dominio::servicios::presupuesto_servicio::{
    ResultadoCopiaPresupuesto, ServicioPresupuestos, SolicitudPresupuesto,
};
use gfp_dominio::servicios::transferencia_servicio::{
    ServicioTransferencias, SolicitudTransferencia,
};
use tempfile::NamedTempFile;

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).expect("Fecha válida")
}

#[test]
fn flujo_completo_end_to_end() {
    let archivo = NamedTempFile::new().expect("No se pudo crear archivo temporal");
    let db = BaseDatosSqlite::abrir(archivo.path()).expect("Error al abrir BD en disco");

    let mut repo_monedas = db.monedas();
    let mut repo_categorias = db.categorias();
    let mut repo_cuentas = db.cuentas();
    let mut repo_movimientos = db.movimientos();
    let repo_presupuestos = db.presupuestos();

    let cat_salario = ServicioCategorias::crear(
        &mut repo_categorias,
        NuevaCategoria {
            nombre: "Salario".to_string(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();
    let cat_gastos = ServicioCategorias::crear(
        &mut repo_categorias,
        NuevaCategoria {
            nombre: "Gastos Generales".to_string(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();

    let usd = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        },
    )
    .unwrap();
    let eur = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "EUR".to_string(),
            decimales: 2,
        },
    )
    .unwrap();
    ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "ARS".to_string(),
            decimales: 2,
        },
    )
    .unwrap();

    let banco = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Banco Principal".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd.clone(),
            saldo: 100_000,
        },
    )
    .unwrap();
    let efectivo = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Billetera".to_string(),
            tipo: TipoCuenta::Efectivo,
            moneda: usd.clone(),
            saldo: 20_000,
        },
    )
    .unwrap();
    let visa = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Visa Oro".to_string(),
            tipo: TipoCuenta::TarjetaCredito,
            moneda: usd.clone(),
            saldo: 0,
        },
    )
    .unwrap();

    // Ingreso completado en banco: 100_000 + 50_000 = 150_000
    ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: banco.id,
            categoria_id: Some(cat_salario.id),
            fecha: fecha(2026, 3, 1),
            monto: Dinero {
                monto: 50_000,
                moneda: usd.clone(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Salario".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // Gasto completado en efectivo: 20_000 - 4_500 = 15_500
    ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: efectivo.id,
            categoria_id: Some(cat_gastos.id),
            fecha: fecha(2026, 3, 2),
            monto: Dinero {
                monto: 4_500,
                moneda: usd.clone(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Supermercado".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // Gasto pendiente en efectivo: no afecta el saldo (sigue en 15_500)
    ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: efectivo.id,
            categoria_id: Some(cat_gastos.id),
            fecha: fecha(2026, 3, 3),
            monto: Dinero {
                monto: 3_000,
                moneda: usd.clone(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Reserva pendiente".to_string(),
            estado: EstadoTransaccion::Pendiente,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // Gasto en TarjetaCredito: permite saldo negativo (0 - 35_000 = -35_000)
    ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: visa.id,
            categoria_id: Some(cat_gastos.id),
            fecha: fecha(2026, 3, 4),
            monto: Dinero {
                monto: 35_000,
                moneda: usd,
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Pasaje aéreo".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // Transferencia de banco (150_000 -> 125_000) a efectivo (15_500 -> 40_500)
    ServicioTransferencias::transferir(
        &mut repo_cuentas,
        &mut repo_movimientos,
        SolicitudTransferencia {
            origen_id: banco.id,
            destino_id: efectivo.id,
            fecha: fecha(2026, 3, 5),
            monto: 25_000,
            descripcion: "Retiro cajero".to_string(),
            deuda_id: None,
        },
    )
    .unwrap();

    // Actualizaciones de moneda y cuenta
    let eur_act = ServicioMonedas::actualizar(
        &mut repo_monedas,
        &repo_cuentas,
        &repo_presupuestos,
        &eur.codigo,
        4,
    )
    .unwrap();
    assert_eq!(eur_act.decimales, 4);

    let banco_act = ServicioCuentas::actualizar(
        &mut repo_cuentas,
        banco.id,
        "Banco Renombrado".to_string(),
        TipoCuenta::Inversion,
    )
    .unwrap();
    assert_eq!(banco_act.nombre, "Banco Renombrado");
    assert_eq!(banco_act.tipo, TipoCuenta::Inversion);
    assert_eq!(banco_act.saldo, 125_000);

    // Verificar saldos finales
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, efectivo.id)
            .unwrap()
            .unwrap()
            .saldo,
        40_500
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, visa.id)
            .unwrap()
            .unwrap()
            .saldo,
        -35_000
    );

    // Verificar historial completo y filtrado por cuenta
    assert_eq!(
        ServicioMovimientos::listar(&repo_movimientos)
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&repo_movimientos, banco.id)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&repo_movimientos, efectivo.id)
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&repo_movimientos, visa.id)
            .unwrap()
            .len(),
        1
    );

    // Moneda en uso no permite cambiar decimales ni eliminarse
    let err_decimales = ServicioMonedas::actualizar(
        &mut repo_monedas,
        &repo_cuentas,
        &repo_presupuestos,
        "USD",
        0,
    );
    assert_eq!(
        err_decimales,
        Err(ErrorFinanzas::DecimalesMonedaEnUso("USD".to_string()))
    );
    assert_eq!(
        ServicioMonedas::obtener(&repo_monedas, "USD")
            .unwrap()
            .unwrap()
            .decimales,
        2
    );

    let err_en_uso = ServicioMonedas::eliminar(
        &mut repo_monedas,
        &repo_cuentas,
        &repo_presupuestos,
        "USD",
    );
    assert_eq!(
        err_en_uso,
        Err(ErrorFinanzas::MonedaEnUso("USD".to_string()))
    );

    let err_cat_en_uso = ServicioCategorias::eliminar(
        &mut repo_categorias,
        &repo_movimientos,
        &repo_presupuestos,
        cat_salario.id,
    );
    assert_eq!(
        err_cat_en_uso,
        Err(ErrorFinanzas::CategoriaEnUso(cat_salario.id))
    );

    let ars_eliminada = ServicioMonedas::eliminar(
        &mut repo_monedas,
        &repo_cuentas,
        &repo_presupuestos,
        "ARS",
    )
    .unwrap();
    assert_eq!(ars_eliminada.codigo, "ARS");
    assert_eq!(ServicioMonedas::listar(&repo_monedas).unwrap().len(), 2);
}

#[test]
fn persistencia_entre_sesiones() {
    let archivo = NamedTempFile::new().expect("No se pudo crear archivo temporal");
    let ruta = archivo.path().to_path_buf();

    let (cuenta_id, cat_id, id_mov1, id_mov2);

    // Sesión 1: crear datos, registrar movimientos y cerrar BD
    {
        let db = BaseDatosSqlite::abrir(&ruta).expect("Error al abrir BD en sesión 1");
        let mut repo_monedas = db.monedas();
        let mut repo_categorias = db.categorias();
        let mut repo_cuentas = db.cuentas();
        let mut repo_movimientos = db.movimientos();

        let cat_salario = ServicioCategorias::crear(
            &mut repo_categorias,
            NuevaCategoria {
                nombre: "Salario".to_string(),
                tipo: DireccionFlujo::Entrada,
            },
        )
        .unwrap();

        let usd = ServicioMonedas::crear(
            &mut repo_monedas,
            Moneda {
                codigo: "USD".to_string(),
                decimales: 2,
            },
        )
        .unwrap();

        let cuenta = ServicioCuentas::crear(
            &mut repo_cuentas,
            &repo_monedas,
            NuevaCuenta {
                nombre: "Ahorros".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 10_000,
            },
        )
        .unwrap();

        let m1 = ServicioMovimientos::registrar(
            &mut repo_cuentas,
            &repo_categorias,
            &mut repo_movimientos,
            SolicitudMovimiento {
                cuenta_id: cuenta.id,
                categoria_id: Some(cat_salario.id),
                fecha: fecha(2026, 3, 10),
                monto: Dinero {
                    monto: 5_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Ingreso,
                tipo: DireccionFlujo::Entrada,
                descripcion: "Depósito 1".to_string(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
        )
        .unwrap();

        let m2 = ServicioMovimientos::registrar(
            &mut repo_cuentas,
            &repo_categorias,
            &mut repo_movimientos,
            SolicitudMovimiento {
                cuenta_id: cuenta.id,
                categoria_id: None,
                fecha: fecha(2026, 3, 11),
                monto: Dinero {
                    monto: 2_000,
                    moneda: usd,
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Compra 1".to_string(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
        )
        .unwrap();

        cuenta_id = cuenta.id;
        cat_id = cat_salario.id;
        id_mov1 = m1.id;
        id_mov2 = m2.id;
    }

    // Sesión 2: reabrir mismo archivo, verificar persistencia y autoincremento sin colisión
    {
        let db = BaseDatosSqlite::abrir(&ruta).expect("Error al reabrir BD en sesión 2");
        let repo_monedas = db.monedas();
        let repo_categorias = db.categorias();
        let mut repo_cuentas = db.cuentas();
        let mut repo_movimientos = db.movimientos();

        let usd = ServicioMonedas::obtener(&repo_monedas, "USD")
            .unwrap()
            .expect("USD debe persistir entre sesiones");
        assert_eq!(usd.decimales, 2);

        let cuenta = ServicioCuentas::obtener(&repo_cuentas, cuenta_id)
            .unwrap()
            .expect("La cuenta debe persistir entre sesiones");
        assert_eq!(cuenta.saldo, 13_000);

        let historial_previo = ServicioMovimientos::listar(&repo_movimientos).unwrap();
        assert_eq!(historial_previo.len(), 2);

        let m3 = ServicioMovimientos::registrar(
            &mut repo_cuentas,
            &repo_categorias,
            &mut repo_movimientos,
            SolicitudMovimiento {
                cuenta_id,
                categoria_id: Some(cat_id),
                fecha: fecha(2026, 3, 12),
                monto: Dinero {
                    monto: 1_000,
                    moneda: usd,
                },
                transaccion: ClasificacionTransaccion::Ingreso,
                tipo: DireccionFlujo::Entrada,
                descripcion: "Depósito en nueva sesión".to_string(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
        )
        .unwrap();

        assert_ne!(m3.id, id_mov1, "El nuevo ID no debe colisionar con mov1");
        assert_ne!(m3.id, id_mov2, "El nuevo ID no debe colisionar con mov2");
        assert!(m3.id > id_mov2);
        assert_eq!(
            ServicioMovimientos::listar(&repo_movimientos)
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            ServicioCuentas::obtener(&repo_cuentas, cuenta_id)
                .unwrap()
                .unwrap()
                .saldo,
            14_000
        );
    }
}

#[test]
fn flujos_de_error_sin_corrupcion_de_estado() {
    let archivo = NamedTempFile::new().expect("No se pudo crear archivo temporal");
    let db = BaseDatosSqlite::abrir(archivo.path()).expect("Error al abrir BD en disco");

    let mut repo_monedas = db.monedas();
    let repo_categorias = db.categorias();
    let mut repo_cuentas = db.cuentas();
    let mut repo_movimientos = db.movimientos();

    let usd = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        },
    )
    .unwrap();
    let eur = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "EUR".to_string(),
            decimales: 2,
        },
    )
    .unwrap();

    let cta_usd = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Cuenta USD".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd.clone(),
            saldo: 5_000,
        },
    )
    .unwrap();

    let cta_limite = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Cuenta al Límite".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd.clone(),
            saldo: i64::MAX - 50,
        },
    )
    .unwrap();

    // 1. Moneda incompatible
    let err_moneda = ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: cta_usd.id,
            categoria_id: None,
            fecha: fecha(2026, 3, 15),
            monto: Dinero {
                monto: 1_000,
                moneda: eur,
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Moneda incorrecta".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    );
    assert_eq!(
        err_moneda,
        Err(ErrorFinanzas::MonedaIncompatible {
            esperada: "USD".to_string(),
            recibida: "EUR".to_string(),
        })
    );

    // 2. Saldo insuficiente
    let err_saldo = ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: cta_usd.id,
            categoria_id: None,
            fecha: fecha(2026, 3, 15),
            monto: Dinero {
                monto: 9_000,
                moneda: usd.clone(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Excede saldo".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    );
    assert_eq!(
        err_saldo,
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: cta_usd.id,
            saldo_actual: 5_000,
            monto_requerido: 9_000,
        })
    );

    // 3. Cuenta inexistente
    let inexistente = CuentaId(999);
    let err_cuenta = ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: inexistente,
            categoria_id: None,
            fecha: fecha(2026, 3, 15),
            monto: Dinero {
                monto: 500,
                moneda: usd.clone(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Cuenta inexistente".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    );
    assert_eq!(
        err_cuenta,
        Err(ErrorFinanzas::CuentaNoEncontrada(inexistente))
    );

    // 4. Desbordamiento i64
    let err_overflow = ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: cta_limite.id,
            categoria_id: None,
            fecha: fecha(2026, 3, 15),
            monto: Dinero {
                monto: 100,
                moneda: usd,
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Overflow".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    );
    assert_eq!(err_overflow, Err(ErrorFinanzas::DesbordamientoMonto));

    // Verificar que ningún estado quedó corrupto
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, cta_usd.id)
            .unwrap()
            .unwrap()
            .saldo,
        5_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, cta_limite.id)
            .unwrap()
            .unwrap()
            .saldo,
        i64::MAX - 50
    );
    assert!(ServicioMovimientos::listar(&repo_movimientos)
        .unwrap()
        .is_empty());
}

#[test]
fn atomicidad_transferencia_commit_exitoso() {
    let archivo = NamedTempFile::new().expect("No se pudo crear archivo temporal");
    let db = BaseDatosSqlite::abrir(archivo.path()).expect("Error al abrir BD en disco");

    let mut repo_monedas = db.monedas();
    let mut repo_cuentas = db.cuentas();
    let mut repo_movimientos = db.movimientos();

    let usd = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        },
    )
    .unwrap();

    let origen = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Origen".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd.clone(),
            saldo: 50_000,
        },
    )
    .unwrap();
    let destino = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Destino".to_string(),
            tipo: TipoCuenta::Efectivo,
            moneda: usd,
            saldo: 10_000,
        },
    )
    .unwrap();

    let (mov_salida, mov_entrada) = db
        .ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(
                &mut repo_cuentas,
                &mut repo_movimientos,
                SolicitudTransferencia {
                    origen_id: origen.id,
                    destino_id: destino.id,
                    fecha: fecha(2026, 3, 20),
                    monto: 15_000,
                    descripcion: "Traspaso atómico".to_string(),
                    deuda_id: None,
                },
            )
        })
        .expect("La transferencia dentro de transacción debe confirmarse");

    assert_eq!(mov_salida.cuenta_id, origen.id);
    assert_eq!(mov_entrada.cuenta_id, destino.id);
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, origen.id)
            .unwrap()
            .unwrap()
            .saldo,
        35_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, destino.id)
            .unwrap()
            .unwrap()
            .saldo,
        25_000
    );
    assert_eq!(
        ServicioMovimientos::listar(&repo_movimientos)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn atomicidad_transferencia_rollback_ante_error_intermedio() {
    let archivo = NamedTempFile::new().expect("No se pudo crear archivo temporal");
    let db = BaseDatosSqlite::abrir(archivo.path()).expect("Error al abrir BD en disco");

    let mut repo_monedas = db.monedas();
    let mut repo_cuentas = db.cuentas();
    let mut repo_movimientos = db.movimientos();

    let usd = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        },
    )
    .unwrap();

    let origen = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Origen".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd.clone(),
            saldo: 10_000,
        },
    )
    .unwrap();
    let destino_lleno = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Destino al Límite".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd,
            saldo: i64::MAX - 50,
        },
    )
    .unwrap();

    let resultado = db.ejecutar_en_transaccion(|| {
        ServicioTransferencias::transferir(
            &mut repo_cuentas,
            &mut repo_movimientos,
            SolicitudTransferencia {
                origen_id: origen.id,
                destino_id: destino_lleno.id,
                fecha: fecha(2026, 3, 20),
                monto: 100,
                descripcion: "Debe hacer rollback completo".to_string(),
                deuda_id: None,
            },
        )
    });

    assert_eq!(resultado, Err(ErrorFinanzas::DesbordamientoMonto));

    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, origen.id)
            .unwrap()
            .unwrap()
            .saldo,
        10_000,
        "El saldo de origen debe quedar intacto tras el rollback"
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, destino_lleno.id)
            .unwrap()
            .unwrap()
            .saldo,
        i64::MAX - 50,
        "El saldo de destino debe quedar intacto tras el rollback"
    );
    assert!(
        ServicioMovimientos::listar(&repo_movimientos)
            .unwrap()
            .is_empty(),
        "No debe persistir ningún movimiento parcial tras el rollback"
    );
}

#[test]
fn eliminar_movimiento_de_transferencia_en_sqlite_elimina_par_y_hace_rollback_si_falla() {
    let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
    let mut repo_monedas = db.monedas();
    let repo_categorias = db.categorias();
    let mut repo_cuentas = db.cuentas();
    let mut repo_movimientos = db.movimientos();

    let usd = ServicioMonedas::crear(
        &mut repo_monedas,
        Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        },
    )
    .unwrap();

    let origen = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Banco".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd.clone(),
            saldo: 50_000,
        },
    )
    .unwrap();
    let destino = ServicioCuentas::crear(
        &mut repo_cuentas,
        &repo_monedas,
        NuevaCuenta {
            nombre: "Efectivo".to_string(),
            tipo: TipoCuenta::Efectivo,
            moneda: usd.clone(),
            saldo: 10_000,
        },
    )
    .unwrap();

    let (salida, entrada) = db
        .ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(
                &mut repo_cuentas,
                &mut repo_movimientos,
                SolicitudTransferencia {
                    origen_id: origen.id,
                    destino_id: destino.id,
                    fecha: fecha(2026, 3, 21),
                    monto: 20_000,
                    descripcion: "Retiro".to_string(),
                    deuda_id: None,
                },
            )
        })
        .unwrap();

    assert_eq!(salida.movimiento_asociado_id, Some(entrada.id));
    assert_eq!(entrada.movimiento_asociado_id, Some(salida.id));

    // Eliminar la salida debe borrar también la entrada y restaurar ambos saldos
    db.ejecutar_en_transaccion(|| {
        ServicioMovimientos::eliminar(&mut repo_cuentas, &mut repo_movimientos, salida.id)
    })
    .unwrap();

    assert!(ServicioMovimientos::listar(&repo_movimientos)
        .unwrap()
        .is_empty());
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, origen.id)
            .unwrap()
            .unwrap()
            .saldo,
        50_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, destino.id)
            .unwrap()
            .unwrap()
            .saldo,
        10_000
    );

    // Nueva transferencia, luego se gasta dinero en destino para provocar SaldoInsuficiente al revertir
    let (salida2, entrada2) = db
        .ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(
                &mut repo_cuentas,
                &mut repo_movimientos,
                SolicitudTransferencia {
                    origen_id: origen.id,
                    destino_id: destino.id,
                    fecha: fecha(2026, 3, 22),
                    monto: 20_000,
                    descripcion: "Retiro 2".to_string(),
                    deuda_id: None,
                },
            )
        })
        .unwrap();

    ServicioMovimientos::registrar(
        &mut repo_cuentas,
        &repo_categorias,
        &mut repo_movimientos,
        SolicitudMovimiento {
            cuenta_id: destino.id,
            categoria_id: None,
            fecha: fecha(2026, 3, 22),
            monto: Dinero {
                monto: 25_000,
                moneda: usd,
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Gasto grande".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    let err = db.ejecutar_en_transaccion(|| {
        ServicioMovimientos::eliminar(&mut repo_cuentas, &mut repo_movimientos, salida2.id)
    });
    assert!(matches!(err, Err(ErrorFinanzas::SaldoInsuficiente { .. })));

    // Tras rollback, ambos movimientos de la transferencia siguen existiendo y los saldos no cambian
    assert!(ServicioMovimientos::obtener(&repo_movimientos, salida2.id)
        .unwrap()
        .is_some());
    assert!(ServicioMovimientos::obtener(&repo_movimientos, entrada2.id)
        .unwrap()
        .is_some());
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, origen.id)
            .unwrap()
            .unwrap()
            .saldo,
        30_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cuentas, destino.id)
            .unwrap()
            .unwrap()
            .saldo,
        5_000
    );
}

#[test]
fn presupuestos_persistencia_copia_resumen_e_integridad_en_sqlite() {
    let archivo = NamedTempFile::new().expect("No se pudo crear archivo temporal");
    let ruta = archivo.path().to_path_buf();

    let nov = PeriodoMensual::nuevo(2026, 11).unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    let (cat_salario_id, cat_comida_id, cat_ocio_id);

    // Sesión 1: crear monedas, categorías, cuentas, presupuestos de noviembre y movimientos de diciembre
    {
        let db = BaseDatosSqlite::abrir(&ruta).unwrap();
        let mut repo_mon = db.monedas();
        let mut repo_cat = db.categorias();
        let mut repo_cta = db.cuentas();
        let mut repo_mov = db.movimientos();
        let mut repo_pres = db.presupuestos();

        let usd = ServicioMonedas::crear(
            &mut repo_mon,
            Moneda {
                codigo: "USD".into(),
                decimales: 2,
            },
        )
        .unwrap();
        ServicioMonedas::crear(
            &mut repo_mon,
            Moneda {
                codigo: "EUR".into(),
                decimales: 2,
            },
        )
        .unwrap();

        let salario = ServicioCategorias::crear(
            &mut repo_cat,
            NuevaCategoria {
                nombre: "Salario".into(),
                tipo: DireccionFlujo::Entrada,
            },
        )
        .unwrap();
        let comida = ServicioCategorias::crear(
            &mut repo_cat,
            NuevaCategoria {
                nombre: "Alimentación".into(),
                tipo: DireccionFlujo::Salida,
            },
        )
        .unwrap();
        let ocio = ServicioCategorias::crear(
            &mut repo_cat,
            NuevaCategoria {
                nombre: "Ocio".into(),
                tipo: DireccionFlujo::Salida,
            },
        )
        .unwrap();

        cat_salario_id = salario.id;
        cat_comida_id = comida.id;
        cat_ocio_id = ocio.id;

        let banco = ServicioCuentas::crear(
            &mut repo_cta,
            &repo_mon,
            NuevaCuenta {
                nombre: "Banco".into(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 100_000,
            },
        )
        .unwrap();

        // Presupuesto noviembre (USD) + uno en EUR sin cuentas (para probar protección de moneda)
        ServicioPresupuestos::definir(
            &repo_cat,
            &repo_mon,
            &mut repo_pres,
            SolicitudPresupuesto {
                periodo: nov,
                categoria_id: salario.id,
                codigo_moneda: "USD".into(),
                monto: 300_000,
            },
        )
        .unwrap();
        ServicioPresupuestos::definir(
            &repo_cat,
            &repo_mon,
            &mut repo_pres,
            SolicitudPresupuesto {
                periodo: nov,
                categoria_id: comida.id,
                codigo_moneda: "USD".into(),
                monto: 50_000,
            },
        )
        .unwrap();
        ServicioPresupuestos::definir(
            &repo_cat,
            &repo_mon,
            &mut repo_pres,
            SolicitudPresupuesto {
                periodo: nov,
                categoria_id: ocio.id,
                codigo_moneda: "EUR".into(),
                monto: 15_000,
            },
        )
        .unwrap();

        // Ajuste manual previo en diciembre para Alimentación
        ServicioPresupuestos::definir(
            &repo_cat,
            &repo_mon,
            &mut repo_pres,
            SolicitudPresupuesto {
                periodo: dic,
                categoria_id: comida.id,
                codigo_moneda: "USD".into(),
                monto: 60_000,
            },
        )
        .unwrap();

        // Copiar noviembre -> diciembre en transacción
        let copia = db
            .ejecutar_en_transaccion(|| {
                ServicioPresupuestos::copiar_mes(&mut repo_pres, &repo_mon, nov, dic, "USD")
            })
            .unwrap();
        assert_eq!(
            copia,
            ResultadoCopiaPresupuesto {
                copiados: 1,
                omitidos: 1,
            }
        );

        // Movimientos en diciembre: 1 ingreso completado, 1 gasto completado y 1 gasto pendiente
        ServicioMovimientos::registrar(
            &mut repo_cta,
            &repo_cat,
            &mut repo_mov,
            SolicitudMovimiento {
                cuenta_id: banco.id,
                categoria_id: Some(salario.id),
                fecha: fecha(2026, 12, 1),
                monto: Dinero {
                    monto: 310_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Ingreso,
                tipo: DireccionFlujo::Entrada,
                descripcion: "Nómina".into(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
        )
        .unwrap();
        ServicioMovimientos::registrar(
            &mut repo_cta,
            &repo_cat,
            &mut repo_mov,
            SolicitudMovimiento {
                cuenta_id: banco.id,
                categoria_id: Some(comida.id),
                fecha: fecha(2026, 12, 5),
                monto: Dinero {
                    monto: 65_000,
                    moneda: usd.clone(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Mercado".into(),
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
        )
        .unwrap();
        ServicioMovimientos::registrar(
            &mut repo_cta,
            &repo_cat,
            &mut repo_mov,
            SolicitudMovimiento {
                cuenta_id: banco.id,
                categoria_id: Some(comida.id),
                fecha: fecha(2026, 12, 10),
                monto: Dinero {
                    monto: 20_000,
                    moneda: usd,
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Pendiente".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: None,
            },
        )
        .unwrap();
    }

    // Sesión 2: reabrir como base existente, verificar esquema, integridad y resumen mensual
    {
        let db = BaseDatosSqlite::abrir_existente(&ruta).unwrap();
        let mut repo_mon = db.monedas();
        let mut repo_cat = db.categorias();
        let repo_cta = db.cuentas();
        let repo_mov = db.movimientos();
        let repo_pres = db.presupuestos();

        // Protección de categoría y moneda usadas solo en presupuestos (ocio + EUR)
        assert_eq!(
            ServicioCategorias::eliminar(&mut repo_cat, &repo_mov, &repo_pres, cat_ocio_id),
            Err(ErrorFinanzas::CategoriaEnUso(cat_ocio_id))
        );
        assert_eq!(
            ServicioMonedas::eliminar(&mut repo_mon, &repo_cta, &repo_pres, "EUR"),
            Err(ErrorFinanzas::MonedaEnUso("EUR".into()))
        );
        assert_eq!(
            ServicioMonedas::actualizar(&mut repo_mon, &repo_cta, &repo_pres, "EUR", 0),
            Err(ErrorFinanzas::DecimalesMonedaEnUso("EUR".into()))
        );

        let usd = ServicioMonedas::obtener(&repo_mon, "USD").unwrap().unwrap();
        let resumen = ServicioPresupuestos::calcular_resumen_mensual(
            dic,
            usd,
            &ServicioCategorias::listar(&repo_cat).unwrap(),
            &ServicioPresupuestos::listar(&repo_pres).unwrap(),
            &ServicioMovimientos::listar(&repo_mov).unwrap(),
        )
        .unwrap();

        assert_eq!(resumen.ingresos.presupuestado, 300_000);
        assert_eq!(resumen.ingresos.real, 310_000);
        assert_eq!(resumen.gastos.presupuestado, 60_000);
        assert_eq!(resumen.gastos.real, 65_000);
        assert_eq!(resumen.movimientos_pendientes_excluidos, 1);
        assert_eq!(resumen.balance_presupuestado(), 240_000);
        assert_eq!(resumen.balance_real(), 245_000);

        let p_comida = resumen
            .partidas
            .iter()
            .find(|p| p.categoria.id == cat_comida_id)
            .unwrap();
        assert_eq!(p_comida.estado(), EstadoEjecucionPresupuesto::Excedido);

        let p_salario = resumen
            .partidas
            .iter()
            .find(|p| p.categoria.id == cat_salario_id)
            .unwrap();
        assert_eq!(p_salario.estado(), EstadoEjecucionPresupuesto::EnRango);
    }
}

#[test]
fn persistencia_deuda_tarjeta_cuotas_y_pagos_vinculados_en_sqlite() {
    let dir = tempfile::tempdir().expect("No se pudo crear carpeta temporal");
    let ruta = dir.path().join("cuotas.db");

    let (banco_id, visa_id, deuda_id, pago_salida_id) = {
        let db = BaseDatosSqlite::abrir(&ruta).unwrap();
        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        let mut repo_mon = db.monedas();
        ServicioMonedas::crear(&mut repo_mon, usd.clone()).unwrap();

        let mut repo_cta = db.cuentas();
        let banco = ServicioCuentas::crear(
            &mut repo_cta,
            &repo_mon,
            NuevaCuenta {
                nombre: "Banco".into(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 100_000,
            },
        )
        .unwrap();
        let visa = ServicioCuentas::crear(
            &mut repo_cta,
            &repo_mon,
            NuevaCuenta {
                nombre: "Visa".into(),
                tipo: TipoCuenta::TarjetaCredito,
                moneda: usd.clone(),
                saldo: 0,
            },
        )
        .unwrap();

        let repo_cat = db.categorias();
        let mut repo_mov = db.movimientos();
        let deuda = db
            .ejecutar_en_transaccion(|| {
                ServicioMovimientos::registrar(
                    &mut repo_cta,
                    &repo_cat,
                    &mut repo_mov,
                    SolicitudMovimiento {
                        cuenta_id: visa.id,
                        categoria_id: None,
                        fecha: fecha(2026, 1, 20),
                        monto: Dinero {
                            monto: 30_000,
                            moneda: usd.clone(),
                        },
                        transaccion: ClasificacionTransaccion::Gasto,
                        tipo: DireccionFlujo::Salida,
                        descripcion: "Monitor".into(),
                        estado: EstadoTransaccion::Pendiente,
                        cuotas_totales: Some(3),
                    },
                )
            })
            .unwrap();

        let (sal, ent) = db
            .ejecutar_en_transaccion(|| {
                ServicioTransferencias::transferir(
                    &mut repo_cta,
                    &mut repo_mov,
                    SolicitudTransferencia {
                        origen_id: banco.id,
                        destino_id: visa.id,
                        fecha: fecha(2026, 2, 1),
                        monto: 35_000, // adelanto
                        descripcion: "Pago con adelanto".into(),
                        deuda_id: Some(deuda.id),
                    },
                )
            })
            .unwrap();
        assert_eq!(ent.deuda_id, Some(deuda.id));
        (banco.id, visa.id, deuda.id, sal.id)
    };

    // Reabrir desde disco y validar estado persistido
    let db = BaseDatosSqlite::abrir_existente(&ruta).unwrap();
    let mut repo_cta = db.cuentas();
    let mut repo_mov = db.movimientos();

    let deuda = ServicioMovimientos::obtener(&repo_mov, deuda_id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda.estado, EstadoTransaccion::Completado);
    assert_eq!(deuda.cuotas_totales, Some(3));
    assert_eq!(
        ServicioCuentas::obtener(&repo_cta, visa_id)
            .unwrap()
            .unwrap()
            .saldo,
        5_000
    );
    assert_eq!(
        ServicioMovimientos::listar_por_deuda(&repo_mov, deuda_id)
            .unwrap()
            .len(),
        1
    );

    // Eliminar la deuda directamente debe fallar mientras tenga pagos vinculados
    assert_eq!(
        ServicioMovimientos::eliminar(&mut repo_cta, &mut repo_mov, deuda_id),
        Err(ErrorFinanzas::DeudaConPagosVinculados(deuda_id))
    );

    // Eliminar el pago revierte saldos y reabre la deuda a Pendiente
    db.ejecutar_en_transaccion(|| {
        ServicioMovimientos::eliminar(&mut repo_cta, &mut repo_mov, pago_salida_id)
    })
    .unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&repo_cta, banco_id)
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&repo_cta, visa_id)
            .unwrap()
            .unwrap()
            .saldo,
        -30_000
    );
    assert_eq!(
        ServicioMovimientos::obtener(&repo_mov, deuda_id)
            .unwrap()
            .unwrap()
            .estado,
        EstadoTransaccion::Pendiente
    );
}
