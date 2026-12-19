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
        deuda_id: None,
        cuotas_totales: None,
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
    assert_eq!(r.gastos_por_categoria[0].monto, 3_150);
    assert_eq!((r.por_cobrar, r.por_pagar), (800, 350));
    assert_eq!(r.movimientos_pendientes, 2);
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

    // Déficit exacto hasta i64::MIN y desbordamiento al bajar 1 unidad más.
    // Categorías distintas para no desbordar el acumulado combinado de gastos por categoría.
    let categoria_salida = Categoria {
        id: CategoriaId(1),
        nombre: "General".into(),
        tipo: DireccionFlujo::Salida,
    };
    let hasta_min = [
        gasto(hoy, i64::MAX, Some(1)),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(hoy, 1, None)
        },
    ];
    let r = ServicioResumen::calcular(
        periodo,
        hoy,
        cop(),
        &[],
        std::slice::from_ref(&categoria_salida),
        &hasta_min,
    )
    .unwrap();
    assert_eq!(r.actividad().balance(), -i64::MAX);
    assert_eq!(r.balance_proyectado, i64::MIN);

    let bajo_min = [
        gasto(hoy, i64::MAX, Some(1)),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(hoy, 2, None)
        },
    ];
    assert_eq!(
        ServicioResumen::calcular(periodo, hoy, cop(), &[], &[categoria_salida], &bajo_min),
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

#[test]
fn resumen_y_presupuesto_coinciden_en_escenarios_complejos() {
    let hoy = fecha(2024, 3, 15);
    let periodo = PeriodoMensual::nuevo(2024, 3).unwrap();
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
            nombre: "Sin actividad".into(),
            tipo: DireccionFlujo::Salida,
        },
        Categoria {
            id: CategoriaId(4),
            nombre: "Salario".into(),
            tipo: DireccionFlujo::Entrada,
        },
    ];
    let presupuestos = [
        Presupuesto {
            id: PresupuestoId(1),
            periodo,
            categoria_id: CategoriaId(1),
            monto: Dinero {
                monto: 1_000,
                moneda: cop(),
            },
        },
        Presupuesto {
            id: PresupuestoId(2),
            periodo,
            categoria_id: CategoriaId(3),
            monto: Dinero {
                monto: 500,
                moneda: cop(),
            },
        },
    ];
    let movimientos = [
        // Ingresos completados (incluye uno posterior al corte de hoy y uno con categoría incompatible)
        Movimiento {
            categoria_id: Some(CategoriaId(4)),
            ..ingreso(fecha(2024, 3, 10), 4_000)
        },
        Movimiento {
            categoria_id: Some(CategoriaId(1)), // categoría de salida en un ingreso -> sin categoría
            ..ingreso(fecha(2024, 3, 20), 600)
        },
        // Gastos completados: presupuestada, sin presupuesto, sin categoría, incompatible e inexistente
        gasto(fecha(2024, 3, 5), 700, Some(1)),
        gasto(fecha(2024, 3, 25), 300, Some(2)), // posterior a hoy
        gasto(fecha(2024, 3, 12), 150, None),
        gasto(fecha(2024, 3, 13), 50, Some(4)),  // incompatible
        gasto(fecha(2024, 3, 14), 100, Some(99)), // inexistente
        // Pendientes del mes (deben excluirse del real y contarse aparte)
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..ingreso(fecha(2024, 3, 28), 800)
        },
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(fecha(2024, 3, 29), 250, Some(1))
        },
        // Transferencias completadas y pendientes (nunca cuentan en actividad ni pendientes)
        Movimiento {
            transaccion: ClasificacionTransaccion::Transferencia,
            ..gasto(fecha(2024, 3, 10), 999, None)
        },
        Movimiento {
            transaccion: ClasificacionTransaccion::Transferencia,
            estado: EstadoTransaccion::Pendiente,
            ..ingreso(fecha(2024, 3, 11), 888)
        },
        // Otra moneda en el mismo mes
        Movimiento {
            monto: Dinero {
                monto: 5_000,
                moneda: usd(),
            },
            ..gasto(fecha(2024, 3, 10), 5_000, Some(1))
        },
        // Febrero bisiesto (mes anterior en histórico y comparativa)
        gasto(fecha(2024, 2, 29), 400, Some(1)),
        gasto(fecha(2024, 2, 10), 200, Some(1)),
        // Cambio de año dentro de la ventana de 6 meses
        ingreso(fecha(2023, 12, 31), 300),
    ];

    let r = ServicioResumen::calcular(periodo, hoy, cop(), &[], &categorias, &movimientos).unwrap();
    let p = ServicioPresupuestos::calcular_resumen_mensual(
        periodo,
        cop(),
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();
    let combinado = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        cop(),
        &[],
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();
    assert_eq!(combinado.financiero, r);
    assert_eq!(combinado.presupuesto, Ok(p.clone()));

    // Paridad exacta de actividad mensual y pendientes
    assert_eq!(r.actividad().ingresos, 4_600);
    assert_eq!(r.actividad().ingresos, p.ingresos.real);
    assert_eq!(r.actividad().gastos, 1_300);
    assert_eq!(r.actividad().gastos, p.gastos.real);
    assert_eq!(p.ingresos.sin_categoria, 600);
    assert_eq!(p.gastos.sin_categoria, 300);
    assert_eq!(r.movimientos_pendientes, 2);
    assert_eq!(r.movimientos_pendientes, p.movimientos_pendientes_excluidos);

    // Un desbordamiento exclusivo de metas presupuestarias no invalida el resumen ni los pendientes
    let presupuestos_desbordados = [
        Presupuesto {
            id: PresupuestoId(10),
            periodo,
            categoria_id: CategoriaId(1),
            monto: Dinero {
                monto: i64::MAX,
                moneda: cop(),
            },
        },
        Presupuesto {
            id: PresupuestoId(11),
            periodo,
            categoria_id: CategoriaId(2),
            monto: Dinero {
                monto: 1,
                moneda: cop(),
            },
        },
    ];
    let combinado_con_error = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        cop(),
        &[],
        &categorias,
        &presupuestos_desbordados,
        &movimientos,
    )
    .unwrap();
    assert_eq!(combinado_con_error.financiero, r);
    assert_eq!(
        combinado_con_error.presupuesto,
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    // Suma de categorías + sin categoría incluye gastos completados y pendientes del mes
    let suma_categorias: i64 = r.gastos_por_categoria.iter().map(|g| g.monto).sum();
    assert_eq!(suma_categorias, r.actividad().gastos + r.por_pagar);
    assert_eq!(
        r.gastos_por_categoria
            .iter()
            .find(|g| g.categoria.as_ref().map(|c| c.id) == Some(CategoriaId(1)))
            .map(|g| g.monto),
        Some(950)
    );
    assert_eq!(
        r.gastos_por_categoria
            .iter()
            .find(|g| g.categoria.as_ref().map(|c| c.id) == Some(CategoriaId(2)))
            .map(|g| g.monto),
        Some(300)
    );
    assert_eq!(
        r.gastos_por_categoria
            .iter()
            .find(|g| g.categoria.is_none())
            .map(|g| g.monto),
        Some(p.gastos.sin_categoria)
    );

    // Comparativa respeta el corte del día 15 sin recortar totales del mes ni el histórico
    assert_eq!(r.comparacion.hasta_dia, Some(15));
    assert_eq!(r.comparacion.seleccionado.ingresos, 4_000);
    assert_eq!(r.comparacion.seleccionado.gastos, 1_000);
    assert_eq!(r.comparacion.anterior.gastos, 200);
    assert_eq!(r.historico[4].gastos, 600); // febrero completo incluyendo día 29
    assert_eq!(r.historico[2].ingresos, 300); // diciembre 2023

    // Presupuesto conserva partida sin actividad y categoría con actividad sin presupuesto
    assert!(p.partidas.iter().any(|part| part.categoria.id == CategoriaId(3) && part.real == 0));
    assert!(p.partidas.iter().any(|part| part.categoria.id == CategoriaId(2) && !part.tiene_presupuesto()));

    // Período vacío
    let vacio_periodo = PeriodoMensual::nuevo(2025, 1).unwrap();
    let r_vacio = ServicioResumen::calcular(
        vacio_periodo,
        fecha(2025, 1, 10),
        cop(),
        &[],
        &categorias,
        &movimientos,
    )
    .unwrap();
    let p_vacio = ServicioPresupuestos::calcular_resumen_mensual(
        vacio_periodo,
        cop(),
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();
    assert_eq!(r_vacio.actividad().ingresos, p_vacio.ingresos.real);
    assert_eq!(r_vacio.actividad().gastos, p_vacio.gastos.real);
    assert_eq!(r_vacio.movimientos_pendientes, 0);
    assert_eq!(p_vacio.movimientos_pendientes_excluidos, 0);
}

#[test]
fn presupuesto_excedido_excluye_pendientes_del_real_y_conserva_ejecucion_exacta() {
    use gfp_dominio::entidades::EstadoEjecucionPresupuesto;

    let hoy = fecha(2026, 3, 15);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let categorias = [Categoria {
        id: CategoriaId(1),
        nombre: "Servicios".into(),
        tipo: DireccionFlujo::Salida,
    }];
    let presupuestos = [Presupuesto {
        id: PresupuestoId(1),
        periodo,
        categoria_id: CategoriaId(1),
        monto: Dinero {
            monto: 25_000,
            moneda: cop(),
        },
    }];
    let movimientos = [
        gasto(hoy, 45_000, Some(1)),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(hoy, 5_000, Some(1))
        },
    ];

    let combinado = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        cop(),
        &[],
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();
    let pres = combinado.presupuesto.unwrap();

    assert_eq!(combinado.financiero.actividad().gastos, 45_000);
    assert_eq!(combinado.financiero.por_pagar, 5_000);
    assert_eq!(combinado.financiero.movimientos_pendientes, 1);
    assert_eq!(combinado.financiero.balance_proyectado, -50_000);

    assert_eq!(pres.gastos.presupuestado, 25_000);
    assert_eq!(pres.gastos.real, 45_000);
    assert_eq!(pres.gastos.porcentaje_ejecucion(), Some(180.0));
    assert_eq!(pres.gastos.diferencia(&DireccionFlujo::Salida), -20_000);
    assert_eq!(
        pres.gastos.estado(&DireccionFlujo::Salida),
        EstadoEjecucionPresupuesto::Excedido
    );
    assert_eq!(pres.movimientos_pendientes_excluidos, 1);
}

#[test]
fn deuda_en_cuotas_permanece_visible_en_plazo_estipulado_y_descuenta_abonos() {
    // Compra en enero 2026 a 3 cuotas -> 3 cuotas por pagar: feb, mar y abr 2026
    let deuda_3 = Movimiento {
        id: MovimientoId(9),
        cuenta_id: CuentaId(4),
        estado: EstadoTransaccion::Pendiente,
        cuotas_totales: Some(3),
        ..gasto(fecha(2026, 1, 15), 300_000, None)
    };
    assert_eq!(
        deuda_3.periodo_inicio_cuotas(),
        Some(PeriodoMensual::nuevo(2026, 2).unwrap())
    );
    assert_eq!(
        deuda_3.periodo_fin_estipulado(),
        PeriodoMensual::nuevo(2026, 4).unwrap()
    );
    for mes in [1, 2, 3, 4] {
        assert!(deuda_3.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, mes).unwrap()));
    }
    assert!(!deuda_3.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, 5).unwrap()));

    // Compra en enero 2026 a 12 cuotas -> 12 cuotas por pagar: feb 2026 .. ene 2027
    let deuda = Movimiento {
        id: MovimientoId(10),
        cuenta_id: CuentaId(4),
        estado: EstadoTransaccion::Pendiente,
        cuotas_totales: Some(12),
        ..gasto(fecha(2026, 1, 15), 1_200_000, None)
    };
    let pago_feb = Movimiento {
        id: MovimientoId(11),
        cuenta_id: CuentaId(4),
        transaccion: ClasificacionTransaccion::Transferencia,
        tipo: DireccionFlujo::Entrada,
        estado: EstadoTransaccion::Completado,
        deuda_id: Some(deuda.id),
        ..ingreso(fecha(2026, 2, 10), 200_000)
    };
    let movimientos = [deuda, pago_feb];

    // Antes del inicio (dic 2025): no aparece
    let dic_2025 = ServicioResumen::calcular(
        PeriodoMensual::nuevo(2025, 12).unwrap(),
        fecha(2025, 12, 20),
        cop(),
        &[],
        &[],
        &movimientos,
    )
    .unwrap();
    assert_eq!(dic_2025.por_pagar, 0);
    assert_eq!(dic_2025.movimientos_pendientes, 0);

    // Dentro del plazo estipulado, incluso más allá de 6 meses (oct 2026)
    let oct_2026 = ServicioResumen::calcular(
        PeriodoMensual::nuevo(2026, 10).unwrap(),
        fecha(2026, 10, 15),
        cop(),
        &[],
        &[],
        &movimientos,
    )
    .unwrap();
    assert_eq!(oct_2026.por_pagar, 1_000_000);
    assert_eq!(oct_2026.movimientos_pendientes, 1);
    assert_eq!(oct_2026.actividad().gastos, 0);

    // Último mes estipulado (ene 2027 = cuota 12 de 12): sigue visible
    let ene_2027 = ServicioResumen::calcular(
        PeriodoMensual::nuevo(2027, 1).unwrap(),
        fecha(2027, 1, 15),
        cop(),
        &[],
        &[],
        &movimientos,
    )
    .unwrap();
    assert_eq!(ene_2027.por_pagar, 1_000_000);
    assert_eq!(ene_2027.movimientos_pendientes, 1);

    // Mes posterior al plazo estipulado (feb 2027): ya no figura en el mes
    let feb_2027 = ServicioResumen::calcular(
        PeriodoMensual::nuevo(2027, 2).unwrap(),
        fecha(2027, 2, 15),
        cop(),
        &[],
        &[],
        &movimientos,
    )
    .unwrap();
    assert_eq!(feb_2027.por_pagar, 0);
    assert_eq!(feb_2027.movimientos_pendientes, 0);
}

#[test]
fn gastos_por_categoria_incluye_pendientes_del_mes_sin_duplicar_cuotas() {
    let hoy = fecha(2026, 12, 19);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let cat_a = Categoria {
        id: CategoriaId(1),
        nombre: "Renta".into(),
        tipo: DireccionFlujo::Salida,
    };
    let cat_b = Categoria {
        id: CategoriaId(2),
        nombre: "Tecnología".into(),
        tipo: DireccionFlujo::Salida,
    };
    let categorias = [cat_a.clone(), cat_b.clone()];
    let deuda = Movimiento {
        id: MovimientoId(2),
        cuenta_id: CuentaId(4),
        estado: EstadoTransaccion::Pendiente,
        cuotas_totales: Some(4),
        ..gasto(fecha(2026, 12, 10), 1_500_000, Some(2))
    };
    let movimientos = [
        gasto(fecha(2026, 12, 5), 350_000, Some(1)),
        deuda.clone(),
        Movimiento {
            id: MovimientoId(3),
            cuenta_id: CuentaId(4),
            transaccion: ClasificacionTransaccion::Transferencia,
            tipo: DireccionFlujo::Entrada,
            estado: EstadoTransaccion::Completado,
            deuda_id: Some(deuda.id),
            categoria_id: Some(CategoriaId(2)),
            ..ingreso(fecha(2026, 12, 18), 375_000)
        },
        Movimiento {
            id: MovimientoId(4),
            estado: EstadoTransaccion::Pendiente,
            ..gasto(fecha(2026, 11, 20), 200_000, Some(1))
        },
        Movimiento {
            id: MovimientoId(5),
            estado: EstadoTransaccion::Pendiente,
            ..ingreso(fecha(2026, 12, 15), 500_000)
        },
        Movimiento {
            id: MovimientoId(6),
            estado: EstadoTransaccion::Pendiente,
            monto: Dinero {
                monto: 100,
                moneda: usd(),
            },
            ..gasto(fecha(2026, 12, 12), 100, Some(2))
        },
    ];

    let combinado = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        cop(),
        &[],
        &categorias,
        &[],
        &movimientos,
    )
    .unwrap();
    let r = combinado.financiero;
    let p = combinado.presupuesto.unwrap();

    let distribucion: Vec<_> = r
        .gastos_por_categoria
        .iter()
        .map(|g| (g.categoria.as_ref().map(|c| c.id), g.monto))
        .collect();
    assert_eq!(
        distribucion,
        [
            (Some(CategoriaId(2)), 1_500_000),
            (Some(CategoriaId(1)), 350_000),
        ]
    );
    assert_eq!(r.actividad().gastos, 350_000);
    assert_eq!(p.gastos.real, 350_000);

    // Mes con únicamente gastos pendientes: actividad real 0, pero la dona refleja la deuda.
    let solo_pendiente = [deuda];
    let r_solo_pendiente =
        ServicioResumen::calcular(periodo, hoy, cop(), &[], &categorias, &solo_pendiente)
            .unwrap();
    assert_eq!(r_solo_pendiente.actividad().gastos, 0);
    assert_eq!(
        r_solo_pendiente
            .gastos_por_categoria
            .iter()
            .map(|g| (g.categoria.as_ref().map(|c| c.id), g.monto))
            .collect::<Vec<_>>(),
        [(Some(CategoriaId(2)), 1_500_000)]
    );
}
