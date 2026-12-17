use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, CuentaId, Dinero, DireccionFlujo,
    EstadoTransaccion, Moneda, Movimiento, MovimientoId, NaiveDate, PeriodoMensual, Presupuesto,
    PresupuestoId, ResumenFinanciero, SituacionActual, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::presupuesto_servicio::ServicioPresupuestos;
use gfp_dominio::servicios::resumen_servicio::ServicioResumen;

fn cop() -> Moneda {
    Moneda {
        codigo: "COP".into(),
        decimales: 0,
    }
}

fn usd() -> Moneda {
    Moneda {
        codigo: "USD".into(),
        decimales: 2,
    }
}

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
}

fn cuenta(id: i64, tipo: TipoCuenta, saldo: i64) -> Cuenta {
    Cuenta {
        id: CuentaId(id),
        nombre: format!("Cuenta {id}"),
        tipo,
        moneda: cop(),
        saldo,
    }
}

fn ingreso(fecha: NaiveDate, monto: i64) -> Movimiento {
    Movimiento {
        id: MovimientoId(1),
        fecha,
        monto: Dinero {
            monto,
            moneda: cop(),
        },
        cuenta_id: CuentaId(1),
        categoria_id: None,
        transaccion: ClasificacionTransaccion::Ingreso,
        tipo: DireccionFlujo::Entrada,
        descripcion: String::new(),
        estado: EstadoTransaccion::Completado,
        movimiento_asociado_id: None,
    }
}

fn gasto(fecha: NaiveDate, monto: i64, categoria: Option<i64>) -> Movimiento {
    Movimiento {
        transaccion: ClasificacionTransaccion::Gasto,
        tipo: DireccionFlujo::Salida,
        categoria_id: categoria.map(CategoriaId),
        ..ingreso(fecha, monto)
    }
}

fn resumen(hoy: NaiveDate, movimientos: &[Movimiento]) -> ResumenFinanciero {
    ServicioResumen::calcular(
        PeriodoMensual::desde_fecha(hoy),
        hoy,
        cop(),
        &[],
        &[],
        movimientos,
    )
    .unwrap()
}

#[test]
fn situacion_actual_separa_inversiones_y_no_compensa_deudas_entre_tarjetas() {
    let cuentas = [
        cuenta(1, TipoCuenta::Efectivo, 200),
        cuenta(2, TipoCuenta::Banco, 800),
        cuenta(3, TipoCuenta::Inversion, 2_000),
        cuenta(4, TipoCuenta::TarjetaCredito, -350),
        cuenta(5, TipoCuenta::TarjetaCredito, 50),
        cuenta(6, TipoCuenta::TarjetaCredito, -100),
        Cuenta {
            moneda: usd(),
            ..cuenta(7, TipoCuenta::Banco, 12_345)
        },
    ];
    let hoy = fecha(2026, 3, 15);
    for mes in [1, 3] {
        let periodo = PeriodoMensual::nuevo(2026, mes).unwrap();
        let r = ServicioResumen::calcular(periodo, hoy, cop(), &cuentas, &[], &[]).unwrap();
        assert_eq!(
            r.situacion,
            SituacionActual {
                disponible: 1_000,
                inversiones: 2_000,
                deudas: 450,
                patrimonio: 2_600,
            }
        );
        assert_eq!(r.actividad().balance(), 0);
    }
}

#[test]
fn invertir_por_transferencia_no_genera_ingresos_ni_gastos() {
    let hoy = fecha(2026, 3, 10);
    let cuentas = [
        cuenta(1, TipoCuenta::Banco, 600),
        cuenta(2, TipoCuenta::Inversion, 400),
    ];
    let movimientos = [
        Movimiento {
            transaccion: ClasificacionTransaccion::Transferencia,
            movimiento_asociado_id: Some(MovimientoId(2)),
            ..gasto(hoy, 400, None)
        },
        Movimiento {
            id: MovimientoId(2),
            cuenta_id: CuentaId(2),
            transaccion: ClasificacionTransaccion::Transferencia,
            movimiento_asociado_id: Some(MovimientoId(1)),
            ..ingreso(hoy, 400)
        },
    ];
    let r = ServicioResumen::calcular(
        PeriodoMensual::desde_fecha(hoy),
        hoy,
        cop(),
        &cuentas,
        &[],
        &movimientos,
    )
    .unwrap();
    assert_eq!(r.situacion.disponible, 600);
    assert_eq!(r.situacion.patrimonio, 1_000);
    assert_eq!((r.actividad().ingresos, r.actividad().gastos), (0, 0));
    assert!(r.gastos_por_categoria.is_empty());
}

#[test]
fn pendientes_del_mes_solo_afectan_la_proyeccion() {
    let hoy = fecha(2026, 3, 10);
    let pendiente = EstadoTransaccion::Pendiente;
    let movimientos = [
        ingreso(hoy, 4_000),
        gasto(hoy, 2_800, None),
        Movimiento {
            estado: pendiente.clone(),
            ..ingreso(fecha(2026, 3, 31), 800)
        },
        Movimiento {
            estado: pendiente.clone(),
            ..gasto(hoy, 350, None)
        },
        Movimiento {
            estado: pendiente.clone(),
            ..ingreso(fecha(2026, 2, 28), 100)
        },
        Movimiento {
            estado: pendiente.clone(),
            ..gasto(fecha(2026, 4, 1), 120, None)
        },
        Movimiento {
            estado: pendiente,
            monto: Dinero {
                moneda: usd(),
                monto: 500,
            },
            ..ingreso(hoy, 500)
        },
        Movimiento {
            monto: Dinero {
                moneda: usd(),
                monto: 900,
            },
            ..gasto(hoy, 900, None)
        },
    ];
    let r = resumen(hoy, &movimientos);
    assert_eq!(r.actividad().balance(), 1_200);
    assert_eq!(r.actividad().tasa_ahorro(), Some(30.0));
    assert_eq!(r.gastos_por_categoria[0].monto, 2_800);
    assert_eq!((r.por_cobrar, r.por_pagar), (800, 350));
    assert_eq!(r.balance_proyectado, 1_650);
    assert_eq!(r.comparacion.anterior.ingresos, 0);
}

#[test]
fn distribucion_de_gastos_coincide_con_presupuesto_incluso_sin_categoria() {
    let hoy = fecha(2026, 3, 10);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let categorias = [
        Categoria {
            id: CategoriaId(1),
            nombre: "Transporte".into(),
            tipo: DireccionFlujo::Salida,
        },
        Categoria {
            id: CategoriaId(2),
            nombre: "Comida".into(),
            tipo: DireccionFlujo::Salida,
        },
        Categoria {
            id: CategoriaId(3),
            nombre: "Salario".into(),
            tipo: DireccionFlujo::Entrada,
        },
    ];
    let movimientos = [
        ingreso(hoy, 200),
        gasto(hoy, 20, Some(1)),
        gasto(hoy, 30, Some(2)),
        gasto(hoy, 50, Some(2)),
        gasto(hoy, 10, None),
        gasto(hoy, 5, Some(3)),
        gasto(hoy, 15, Some(99)),
        gasto(fecha(2026, 2, 28), 100, Some(1)),
    ];
    let r = ServicioResumen::calcular(periodo, hoy, cop(), &[], &categorias, &movimientos).unwrap();
    let p = ServicioPresupuestos::calcular_resumen_mensual(
        periodo,
        cop(),
        &categorias,
        &[],
        &movimientos,
    )
    .unwrap();
    let distribucion: Vec<_> = r
        .gastos_por_categoria
        .iter()
        .map(|g| (g.categoria.as_ref().map(|c| c.id), g.monto))
        .collect();
    assert_eq!(
        distribucion,
        [
            (Some(CategoriaId(2)), 80),
            (None, 30),
            (Some(CategoriaId(1)), 20)
        ]
    );
    assert_eq!(r.actividad().gastos, 130);
    assert_eq!(r.actividad().gastos, p.gastos.real);
    assert_eq!(r.actividad().ingresos, p.ingresos.real);
    assert_eq!(r.gastos_por_categoria[1].monto, p.gastos.sin_categoria);
}

#[test]
fn comparacion_actual_incluye_el_dia_de_corte_sin_recortar_el_historico() {
    let hoy = fecha(2026, 1, 10);
    let movimientos = [
        ingreso(fecha(2025, 12, 10), 100),
        ingreso(fecha(2025, 12, 11), 400),
        gasto(fecha(2025, 12, 1), 200, None),
        ingreso(hoy, 150),
        gasto(hoy, 150, None),
        gasto(fecha(2026, 1, 11), 20, None),
    ];
    let r = resumen(hoy, &movimientos);
    assert_eq!(r.comparacion.hasta_dia, Some(10));
    assert_eq!(r.comparacion.variacion_ingresos(), Some(50.0));
    assert_eq!(r.comparacion.variacion_gastos(), Some(-25.0));
    assert_eq!(r.comparacion.variacion_balance(), Some(100.0));
    assert_eq!(r.historico[4].ingresos, 500);
    assert_eq!(r.actividad().gastos, 170);
}

#[test]
fn historico_de_seis_meses_completos_con_saltos_y_anio_bisiesto() {
    let periodo = PeriodoMensual::nuevo(2024, 3).unwrap();
    let movimientos = [
        ingreso(fecha(2024, 4, 1), 999),
        ingreso(fecha(2024, 3, 31), 150),
        ingreso(fecha(2023, 9, 30), 999),
        ingreso(fecha(2023, 10, 1), 20),
        ingreso(fecha(2024, 2, 29), 100),
    ];
    let r = ServicioResumen::calcular(periodo, fecha(2024, 4, 2), cop(), &[], &[], &movimientos)
        .unwrap();
    assert_eq!(r.historico.map(|a| a.periodo.mes()), [10, 11, 12, 1, 2, 3]);
    assert_eq!(r.historico.map(|a| a.ingresos), [20, 0, 0, 0, 100, 150]);
    assert_eq!(r.comparacion.hasta_dia, None);
    assert_eq!(r.comparacion.variacion_ingresos(), Some(50.0));
}

#[test]
fn sin_base_no_hay_porcentajes_y_el_deficit_no_se_oculta() {
    let hoy = fecha(2026, 3, 31);
    let vacio = resumen(hoy, &[]);
    assert_eq!(vacio.balance_proyectado, 0);
    assert!(
        vacio
            .historico
            .iter()
            .all(|a| a.ingresos == 0 && a.gastos == 0)
    );
    let r = resumen(hoy, &[gasto(hoy, 150, None)]);
    assert_eq!(r.actividad().balance(), -150);
    assert_eq!(r.actividad().tasa_ahorro(), None);
    assert_eq!(r.comparacion.variacion_gastos(), None);
    assert_eq!(r.comparacion.variacion_balance(), None);
    let r = resumen(hoy, &[ingreso(hoy, 100), gasto(hoy, 150, None)]);
    assert_eq!(r.actividad().tasa_ahorro(), Some(-50.0));
    assert_eq!(r.comparacion.variacion_ingresos(), None);
}

#[test]
fn los_desbordamientos_no_producen_importes_incorrectos() {
    let hoy = fecha(2026, 3, 1);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let calcular = |cuentas: &[Cuenta], movimientos: &[Movimiento]| {
        ServicioResumen::calcular(periodo, hoy, cop(), cuentas, &[], movimientos)
    };
    let tarjeta = cuenta(1, TipoCuenta::TarjetaCredito, i64::MIN);
    assert_eq!(
        calcular(&[tarjeta], &[]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    let ingresos = [ingreso(hoy, i64::MAX), ingreso(hoy, 1)];
    assert_eq!(
        calcular(&[], &ingresos),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    let proyeccion = [
        ingreso(hoy, i64::MAX),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..ingreso(hoy, 1)
        },
    ];
    assert_eq!(
        calcular(&[], &proyeccion),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}

#[test]
fn situacion_y_proyeccion_compensan_sumas_intermedias_en_rango_amplio() {
    let hoy = fecha(2026, 3, 1);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let cuentas_a = [
        cuenta(1, TipoCuenta::Banco, i64::MAX),
        cuenta(2, TipoCuenta::Efectivo, 100),
        cuenta(3, TipoCuenta::Banco, -100),
        cuenta(4, TipoCuenta::TarjetaCredito, -50),
    ];
    let cuentas_b = [
        cuenta(3, TipoCuenta::Banco, -100),
        cuenta(1, TipoCuenta::Banco, i64::MAX),
        cuenta(4, TipoCuenta::TarjetaCredito, -50),
        cuenta(2, TipoCuenta::Efectivo, 100),
    ];
    for cuentas in [cuentas_a, cuentas_b] {
        let r = ServicioResumen::calcular(periodo, hoy, cop(), &cuentas, &[], &[]).unwrap();
        assert_eq!(r.situacion.disponible, i64::MAX);
        assert_eq!(r.situacion.deudas, 50);
        assert_eq!(r.situacion.patrimonio, i64::MAX - 50);
    }

    // balance = i64::MAX, +100 - 100 compensa sin desbordar
    let compensado = [
        ingreso(hoy, i64::MAX),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..ingreso(hoy, 100)
        },
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(hoy, 100, None)
        },
    ];
    let r = resumen(hoy, &compensado);
    assert_eq!(r.actividad().balance(), i64::MAX);
    assert_eq!(r.balance_proyectado, i64::MAX);

    // Déficit exacto hasta i64::MIN y desbordamiento al bajar 1 unidad más
    let hasta_min = [
        gasto(hoy, i64::MAX, None),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(hoy, 1, None)
        },
    ];
    let r = resumen(hoy, &hasta_min);
    assert_eq!(r.actividad().balance(), -i64::MAX);
    assert_eq!(r.balance_proyectado, i64::MIN);

    let bajo_min = [
        gasto(hoy, i64::MAX, None),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(hoy, 2, None)
        },
    ];
    assert_eq!(
        ServicioResumen::calcular(periodo, hoy, cop(), &[], &[], &bajo_min),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}

#[test]
fn cuenta_conserva_validaciones_y_limites_de_saldo() {
    let mut banco = cuenta(1, TipoCuenta::Banco, i64::MAX);
    let uno_cop = Dinero {
        monto: 1,
        moneda: cop(),
    };
    let uno_usd = Dinero {
        monto: 1,
        moneda: usd(),
    };
    let cero_cop = Dinero {
        monto: 0,
        moneda: cop(),
    };
    assert_eq!(
        banco.aplicar_flujo(&cero_cop, &DireccionFlujo::Entrada),
        Err(ErrorFinanzas::MontoInvalido(0))
    );
    assert_eq!(
        banco.aplicar_flujo(&uno_usd, &DireccionFlujo::Entrada),
        Err(ErrorFinanzas::MonedaIncompatible {
            esperada: "COP".into(),
            recibida: "USD".into(),
        })
    );
    assert_eq!(
        banco.aplicar_flujo(&uno_cop, &DireccionFlujo::Entrada),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    let mut efectivo = cuenta(2, TipoCuenta::Efectivo, 10);
    assert_eq!(
        efectivo.aplicar_flujo(
            &Dinero {
                monto: 11,
                moneda: cop(),
            },
            &DireccionFlujo::Salida,
        ),
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: CuentaId(2),
            saldo_actual: 10,
            monto_requerido: 11,
        })
    );

    let mut tarjeta = cuenta(3, TipoCuenta::TarjetaCredito, -i64::MAX);
    tarjeta
        .aplicar_flujo(&uno_cop, &DireccionFlujo::Salida)
        .unwrap();
    assert_eq!(tarjeta.saldo, i64::MIN);
    assert_eq!(
        tarjeta.aplicar_flujo(&uno_cop, &DireccionFlujo::Salida),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}

#[test]
fn presupuesto_detecta_desbordamientos_montos_invalidos_y_diferencia_de_balances() {
    let hoy = fecha(2026, 3, 10);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let categorias = [
        Categoria {
            id: CategoriaId(1),
            nombre: "Vivienda".into(),
            tipo: DireccionFlujo::Salida,
        },
        Categoria {
            id: CategoriaId(2),
            nombre: "Comida".into(),
            tipo: DireccionFlujo::Salida,
        },
        Categoria {
            id: CategoriaId(3),
            nombre: "Salario".into(),
            tipo: DireccionFlujo::Entrada,
        },
        Categoria {
            id: CategoriaId(4),
            nombre: "Bono".into(),
            tipo: DireccionFlujo::Entrada,
        },
    ];
    let pres = |id, cat_id, monto| Presupuesto {
        id: PresupuestoId(id),
        periodo,
        categoria_id: CategoriaId(cat_id),
        monto: Dinero {
            monto,
            moneda: cop(),
        },
    };
    let calcular = |presupuestos: &[Presupuesto], movimientos: &[Movimiento]| {
        ServicioPresupuestos::calcular_resumen_mensual(
            periodo,
            cop(),
            &categorias,
            presupuestos,
            movimientos,
        )
    };

    // Desbordamiento en gasto real por categoría, total y sin categoría
    assert_eq!(
        calcular(&[], &[gasto(hoy, i64::MAX, Some(1)), gasto(hoy, 1, Some(1))]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(&[], &[gasto(hoy, i64::MAX, Some(1)), gasto(hoy, 1, Some(2))]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(&[], &[gasto(hoy, i64::MAX, None), gasto(hoy, 1, None)]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    // Desbordamiento en totales presupuestados de gastos e ingresos
    assert_eq!(
        calcular(&[pres(1, 1, i64::MAX), pres(2, 2, 1)], &[]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(&[pres(3, 3, i64::MAX), pres(4, 4, 1)], &[]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    // Montos <= 0 rechazados en movimientos (completados y pendientes) y presupuestos
    assert_eq!(
        calcular(&[], &[gasto(hoy, 0, Some(1))]),
        Err(ErrorFinanzas::MontoInvalido(0))
    );
    assert_eq!(
        calcular(
            &[],
            &[Movimiento {
                estado: EstadoTransaccion::Pendiente,
                ..ingreso(hoy, -5)
            }]
        ),
        Err(ErrorFinanzas::MontoInvalido(-5))
    );
    assert_eq!(
        calcular(&[pres(1, 1, 0)], &[]),
        Err(ErrorFinanzas::MontoInvalido(0))
    );

    // diferencia_balance: +i64::MAX - (-i64::MAX) excede i64::MAX
    let positivo_extremo = calcular(&[pres(1, 1, i64::MAX)], &[ingreso(hoy, i64::MAX)]).unwrap();
    assert_eq!(positivo_extremo.balance_real(), i64::MAX);
    assert_eq!(positivo_extremo.balance_presupuestado(), -i64::MAX);
    assert_eq!(
        positivo_extremo.diferencia_balance(),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        positivo_extremo.gastos.diferencia(&DireccionFlujo::Salida),
        i64::MAX
    );

    // diferencia_balance: -i64::MAX - (+i64::MAX) cae bajo i64::MIN
    let negativo_extremo =
        calcular(&[pres(3, 3, i64::MAX)], &[gasto(hoy, i64::MAX, Some(1))]).unwrap();
    assert_eq!(negativo_extremo.balance_real(), -i64::MAX);
    assert_eq!(negativo_extremo.balance_presupuestado(), i64::MAX);
    assert_eq!(
        negativo_extremo.diferencia_balance(),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        negativo_extremo.gastos.diferencia(&DireccionFlujo::Salida),
        -i64::MAX
    );

    // Frontera exacta i64::MIN y un paso debajo
    let exacto_min = calcular(&[pres(3, 3, 1)], &[gasto(hoy, i64::MAX, Some(1))]).unwrap();
    assert_eq!(exacto_min.diferencia_balance(), Ok(i64::MIN));

    let bajo_min = calcular(&[pres(3, 3, 2)], &[gasto(hoy, i64::MAX, Some(1))]).unwrap();
    assert_eq!(
        bajo_min.diferencia_balance(),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}
