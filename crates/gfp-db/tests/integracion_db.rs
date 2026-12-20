use gfp_db::BaseDatosSqlite;
use gfp_dominio::entidades::{
    Categoria, ClasificacionTransaccion, Cuenta, CuentaId, Dinero, DireccionFlujo,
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
use tempfile::tempdir;

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).expect("fecha válida")
}

fn usd() -> Moneda {
    Moneda {
        codigo: "USD".into(),
        decimales: 2,
    }
}

fn crear_cuenta(
    db: &BaseDatosSqlite,
    nombre: &str,
    tipo: TipoCuenta,
    moneda: Moneda,
    saldo: i64,
) -> Cuenta {
    ServicioCuentas::crear(
        &mut db.cuentas(),
        &db.monedas(),
        NuevaCuenta {
            nombre: nombre.into(),
            tipo,
            moneda,
            saldo,
        },
    )
    .unwrap()
}

fn crear_categoria(db: &BaseDatosSqlite, nombre: &str, tipo: DireccionFlujo) -> Categoria {
    ServicioCategorias::crear(
        &mut db.categorias(),
        NuevaCategoria {
            nombre: nombre.into(),
            tipo,
        },
    )
    .unwrap()
}

fn sol_ingreso(cuenta_id: CuentaId, fecha: NaiveDate, monto: i64) -> SolicitudMovimiento {
    SolicitudMovimiento {
        cuenta_id,
        categoria_id: None,
        fecha,
        monto: Dinero {
            monto,
            moneda: usd(),
        },
        transaccion: ClasificacionTransaccion::Ingreso,
        tipo: DireccionFlujo::Entrada,
        descripcion: "Ingreso".into(),
        estado: EstadoTransaccion::Completado,
        cuotas_totales: None,
    }
}

fn sol_gasto(cuenta_id: CuentaId, fecha: NaiveDate, monto: i64) -> SolicitudMovimiento {
    SolicitudMovimiento {
        cuenta_id,
        categoria_id: None,
        fecha,
        monto: Dinero {
            monto,
            moneda: usd(),
        },
        transaccion: ClasificacionTransaccion::Gasto,
        tipo: DireccionFlujo::Salida,
        descripcion: "Gasto".into(),
        estado: EstadoTransaccion::Completado,
        cuotas_totales: None,
    }
}

fn saldo(db: &BaseDatosSqlite, cuenta_id: CuentaId) -> i64 {
    ServicioCuentas::obtener(&db.cuentas(), cuenta_id)
        .unwrap()
        .expect("la cuenta debe existir")
        .saldo
}

#[test]
fn persistencia_entre_sesiones_conserva_entidades_saldos_y_autoincremento() {
    let dir = tempdir().unwrap();
    let ruta = dir.path().join("sesiones.db");

    let (banco_id, efectivo_id, visa_id, cat_salario_id, id_mov1, id_mov2) = {
        let db = BaseDatosSqlite::abrir(&ruta).unwrap();
        ServicioMonedas::crear(&mut db.monedas(), usd()).unwrap();

        let cat_salario = crear_categoria(&db, "Salario", DireccionFlujo::Entrada);
        let cat_gastos = crear_categoria(&db, "Gastos", DireccionFlujo::Salida);

        let banco = crear_cuenta(&db, "Banco", TipoCuenta::Banco, usd(), 100_000);
        let efectivo = crear_cuenta(&db, "Efectivo", TipoCuenta::Efectivo, usd(), 20_000);
        let visa = crear_cuenta(&db, "Visa", TipoCuenta::TarjetaCredito, usd(), 0);

        let mut ing = sol_ingreso(banco.id, fecha(2026, 3, 1), 50_000);
        ing.categoria_id = Some(cat_salario.id);
        let m1 =
            ServicioMovimientos::registrar(&mut db.cuentas(), &db.categorias(), &mut db.movimientos(), ing)
                .unwrap();

        let mut gasto_efec = sol_gasto(efectivo.id, fecha(2026, 3, 2), 4_500);
        gasto_efec.categoria_id = Some(cat_gastos.id);
        ServicioMovimientos::registrar(
            &mut db.cuentas(),
            &db.categorias(),
            &mut db.movimientos(),
            gasto_efec,
        )
        .unwrap();

        let mut gasto_pend = sol_gasto(efectivo.id, fecha(2026, 3, 3), 3_000);
        gasto_pend.estado = EstadoTransaccion::Pendiente;
        ServicioMovimientos::registrar(
            &mut db.cuentas(),
            &db.categorias(),
            &mut db.movimientos(),
            gasto_pend,
        )
        .unwrap();

        let m2 = ServicioMovimientos::registrar(
            &mut db.cuentas(),
            &db.categorias(),
            &mut db.movimientos(),
            sol_gasto(visa.id, fecha(2026, 3, 4), 35_000),
        )
        .unwrap();

        ServicioCuentas::actualizar(
            &mut db.cuentas(),
            banco.id,
            "Banco Renombrado".into(),
            TipoCuenta::Inversion,
        )
        .unwrap();

        (banco.id, efectivo.id, visa.id, cat_salario.id, m1.id, m2.id)
    };

    // Sesión 2: reabrir como base existente y verificar persistencia y autoincremento
    let db = BaseDatosSqlite::abrir_existente(&ruta).unwrap();
    let moneda = ServicioMonedas::obtener(&db.monedas(), "USD")
        .unwrap()
        .expect("USD debe persistir");
    assert_eq!(moneda.decimales, 2);

    let banco = ServicioCuentas::obtener(&db.cuentas(), banco_id)
        .unwrap()
        .unwrap();
    assert_eq!(banco.nombre, "Banco Renombrado");
    assert_eq!(banco.tipo, TipoCuenta::Inversion);
    assert_eq!(banco.saldo, 150_000);
    assert_eq!(saldo(&db, efectivo_id), 15_500);
    assert_eq!(saldo(&db, visa_id), -35_000);

    assert_eq!(ServicioMovimientos::listar(&db.movimientos()).unwrap().len(), 4);
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&db.movimientos(), efectivo_id)
            .unwrap()
            .len(),
        2
    );

    let mut nuevo = sol_ingreso(banco_id, fecha(2026, 3, 12), 1_000);
    nuevo.categoria_id = Some(cat_salario_id);
    let m3 = ServicioMovimientos::registrar(
        &mut db.cuentas(),
        &db.categorias(),
        &mut db.movimientos(),
        nuevo,
    )
    .unwrap();
    assert!(m3.id > id_mov2 && m3.id != id_mov1);
    assert_eq!(saldo(&db, banco_id), 151_000);
}

#[test]
fn atomicidad_transferencia_commit_y_rollback_ante_error_intermedio() {
    let dir = tempdir().unwrap();
    let db = BaseDatosSqlite::abrir(dir.path().join("transferencias.db")).unwrap();
    ServicioMonedas::crear(&mut db.monedas(), usd()).unwrap();

    let origen = crear_cuenta(&db, "Origen", TipoCuenta::Banco, usd(), 50_000);
    let destino = crear_cuenta(&db, "Destino", TipoCuenta::Efectivo, usd(), 10_000);
    let destino_lleno = crear_cuenta(&db, "Al límite", TipoCuenta::Banco, usd(), i64::MAX - 50);

    // 1) Commit exitoso: ambos saldos y movimientos asociados persisten
    let (salida, entrada) = db
        .ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(
                &mut db.cuentas(),
                &mut db.movimientos(),
                SolicitudTransferencia {
                    origen_id: origen.id,
                    destino_id: destino.id,
                    fecha: fecha(2026, 3, 20),
                    monto: 15_000,
                    descripcion: "Traspaso atómico".into(),
                    deuda_id: None,
                },
            )
        })
        .unwrap();

    assert_eq!(salida.movimiento_asociado_id, Some(entrada.id));
    assert_eq!(entrada.movimiento_asociado_id, Some(salida.id));
    assert_eq!(saldo(&db, origen.id), 35_000);
    assert_eq!(saldo(&db, destino.id), 25_000);
    assert_eq!(ServicioMovimientos::listar(&db.movimientos()).unwrap().len(), 2);

    // 2) Rollback ante desbordamiento en el segundo paso (tras debitar origen e insertar salida)
    let err = db.ejecutar_en_transaccion(|| {
        ServicioTransferencias::transferir(
            &mut db.cuentas(),
            &mut db.movimientos(),
            SolicitudTransferencia {
                origen_id: origen.id,
                destino_id: destino_lleno.id,
                fecha: fecha(2026, 3, 20),
                monto: 100,
                descripcion: "Debe revertirse".into(),
                deuda_id: None,
            },
        )
    });
    assert_eq!(err, Err(ErrorFinanzas::DesbordamientoMonto));
    assert_eq!(saldo(&db, origen.id), 35_000);
    assert_eq!(saldo(&db, destino_lleno.id), i64::MAX - 50);
    assert_eq!(ServicioMovimientos::listar(&db.movimientos()).unwrap().len(), 2);
}

#[test]
fn atomicidad_eliminar_transferencia_borra_par_y_hace_rollback_si_falla() {
    let db = BaseDatosSqlite::en_memoria().unwrap();
    ServicioMonedas::crear(&mut db.monedas(), usd()).unwrap();

    let origen = crear_cuenta(&db, "Banco", TipoCuenta::Banco, usd(), 50_000);
    let destino = crear_cuenta(&db, "Efectivo", TipoCuenta::Efectivo, usd(), 10_000);

    // 1) Eliminación exitosa borra el par y restaura ambos saldos
    let (sal1, _) = db
        .ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(
                &mut db.cuentas(),
                &mut db.movimientos(),
                SolicitudTransferencia {
                    origen_id: origen.id,
                    destino_id: destino.id,
                    fecha: fecha(2026, 3, 21),
                    monto: 20_000,
                    descripcion: "Retiro".into(),
                    deuda_id: None,
                },
            )
        })
        .unwrap();

    db.ejecutar_en_transaccion(|| {
        ServicioMovimientos::eliminar(&mut db.cuentas(), &mut db.movimientos(), sal1.id)
    })
    .unwrap();
    assert!(ServicioMovimientos::listar(&db.movimientos()).unwrap().is_empty());
    assert_eq!(saldo(&db, origen.id), 50_000);
    assert_eq!(saldo(&db, destino.id), 10_000);

    // 2) Fallo al revertir la cuenta destino (saldo insuficiente) revierte toda la eliminación
    let (sal2, ent2) = db
        .ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(
                &mut db.cuentas(),
                &mut db.movimientos(),
                SolicitudTransferencia {
                    origen_id: origen.id,
                    destino_id: destino.id,
                    fecha: fecha(2026, 3, 22),
                    monto: 20_000,
                    descripcion: "Retiro 2".into(),
                    deuda_id: None,
                },
            )
        })
        .unwrap();

    ServicioMovimientos::registrar(
        &mut db.cuentas(),
        &db.categorias(),
        &mut db.movimientos(),
        sol_gasto(destino.id, fecha(2026, 3, 22), 25_000),
    )
    .unwrap();

    let err = db.ejecutar_en_transaccion(|| {
        ServicioMovimientos::eliminar(&mut db.cuentas(), &mut db.movimientos(), sal2.id)
    });
    assert!(matches!(err, Err(ErrorFinanzas::SaldoInsuficiente { .. })));
    assert!(ServicioMovimientos::obtener(&db.movimientos(), sal2.id)
        .unwrap()
        .is_some());
    assert!(ServicioMovimientos::obtener(&db.movimientos(), ent2.id)
        .unwrap()
        .is_some());
    assert_eq!(saldo(&db, origen.id), 30_000);
    assert_eq!(saldo(&db, destino.id), 5_000);
}

#[test]
fn persistencia_presupuestos_y_copia_en_transaccion_entre_sesiones() {
    let dir = tempdir().unwrap();
    let ruta = dir.path().join("presupuestos.db");
    let nov = PeriodoMensual::nuevo(2026, 11).unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    {
        let db = BaseDatosSqlite::abrir(&ruta).unwrap();
        ServicioMonedas::crear(&mut db.monedas(), usd()).unwrap();
        let salario = crear_categoria(&db, "Salario", DireccionFlujo::Entrada);
        let comida = crear_categoria(&db, "Alimentación", DireccionFlujo::Salida);
        let banco = crear_cuenta(&db, "Banco", TipoCuenta::Banco, usd(), 100_000);

        for (periodo, cat_id, monto) in [
            (nov, salario.id, 300_000),
            (nov, comida.id, 50_000),
            (dic, comida.id, 60_000), // ajuste previo en destino
        ] {
            ServicioPresupuestos::definir(
                &db.categorias(),
                &db.monedas(),
                &mut db.presupuestos(),
                SolicitudPresupuesto {
                    periodo,
                    categoria_id: cat_id,
                    codigo_moneda: "USD".into(),
                    monto,
                },
            )
            .unwrap();
        }

        let copia = db
            .ejecutar_en_transaccion(|| {
                ServicioPresupuestos::copiar_mes(
                    &mut db.presupuestos(),
                    &db.monedas(),
                    nov,
                    dic,
                    "USD",
                )
            })
            .unwrap();
        assert_eq!(
            copia,
            ResultadoCopiaPresupuesto {
                copiados: 1,
                omitidos: 1,
            }
        );

        let mut ing = sol_ingreso(banco.id, fecha(2026, 12, 1), 310_000);
        ing.categoria_id = Some(salario.id);
        ServicioMovimientos::registrar(&mut db.cuentas(), &db.categorias(), &mut db.movimientos(), ing)
            .unwrap();

        let mut gasto = sol_gasto(banco.id, fecha(2026, 12, 5), 65_000);
        gasto.categoria_id = Some(comida.id);
        ServicioMovimientos::registrar(
            &mut db.cuentas(),
            &db.categorias(),
            &mut db.movimientos(),
            gasto,
        )
        .unwrap();
    }

    // Sesión 2: reabrir y verificar que partidas y resumen coinciden con lo persistido
    let db = BaseDatosSqlite::abrir_existente(&ruta).unwrap();
    assert_eq!(
        ServicioPresupuestos::listar_por_periodo(&db.presupuestos(), dic)
            .unwrap()
            .len(),
        2
    );

    let resumen = ServicioPresupuestos::calcular_resumen_mensual(
        dic,
        usd(),
        &ServicioCategorias::listar(&db.categorias()).unwrap(),
        &ServicioPresupuestos::listar(&db.presupuestos()).unwrap(),
        &ServicioMovimientos::listar(&db.movimientos()).unwrap(),
    )
    .unwrap();
    assert_eq!(resumen.ingresos.presupuestado, 300_000);
    assert_eq!(resumen.ingresos.real, 310_000);
    assert_eq!(resumen.gastos.presupuestado, 60_000);
    assert_eq!(resumen.gastos.real, 65_000);
}

#[test]
fn persistencia_deuda_cuotas_y_reapertura_en_transaccion_entre_sesiones() {
    let dir = tempdir().unwrap();
    let ruta = dir.path().join("cuotas.db");

    let (banco_id, visa_id, deuda_id, pago_salida_id) = {
        let db = BaseDatosSqlite::abrir(&ruta).unwrap();
        ServicioMonedas::crear(&mut db.monedas(), usd()).unwrap();
        let banco = crear_cuenta(&db, "Banco", TipoCuenta::Banco, usd(), 100_000);
        let visa = crear_cuenta(&db, "Visa", TipoCuenta::TarjetaCredito, usd(), 0);

        let mut sol_deuda = sol_gasto(visa.id, fecha(2026, 1, 20), 30_000);
        sol_deuda.estado = EstadoTransaccion::Pendiente;
        sol_deuda.cuotas_totales = Some(3);
        let deuda = db
            .ejecutar_en_transaccion(|| {
                ServicioMovimientos::registrar(
                    &mut db.cuentas(),
                    &db.categorias(),
                    &mut db.movimientos(),
                    sol_deuda,
                )
            })
            .unwrap();

        let (sal, ent) = db
            .ejecutar_en_transaccion(|| {
                ServicioTransferencias::transferir(
                    &mut db.cuentas(),
                    &mut db.movimientos(),
                    SolicitudTransferencia {
                        origen_id: banco.id,
                        destino_id: visa.id,
                        fecha: fecha(2026, 2, 1),
                        monto: 35_000,
                        descripcion: "Pago con adelanto".into(),
                        deuda_id: Some(deuda.id),
                    },
                )
            })
            .unwrap();
        assert_eq!(ent.deuda_id, Some(deuda.id));
        (banco.id, visa.id, deuda.id, sal.id)
    };

    // Reabrir desde disco y validar deuda saldada + reapertura atómica al eliminar el pago
    let db = BaseDatosSqlite::abrir_existente(&ruta).unwrap();
    let deuda = ServicioMovimientos::obtener(&db.movimientos(), deuda_id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda.estado, EstadoTransaccion::Completado);
    assert_eq!(deuda.cuotas_totales, Some(3));
    assert_eq!(saldo(&db, visa_id), 5_000);
    assert_eq!(
        ServicioMovimientos::listar_por_deuda(&db.movimientos(), deuda_id)
            .unwrap()
            .len(),
        1
    );

    db.ejecutar_en_transaccion(|| {
        ServicioMovimientos::eliminar(&mut db.cuentas(), &mut db.movimientos(), pago_salida_id)
    })
    .unwrap();

    assert_eq!(saldo(&db, banco_id), 100_000);
    assert_eq!(saldo(&db, visa_id), -30_000);
    assert_eq!(
        ServicioMovimientos::obtener(&db.movimientos(), deuda_id)
            .unwrap()
            .unwrap()
            .estado,
        EstadoTransaccion::Pendiente
    );
}
