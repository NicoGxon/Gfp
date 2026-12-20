mod common;

use common::{dinero, fecha, moneda_cop, moneda_usd};
use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, CuentaId, DireccionFlujo,
    EstadoTransaccion, Movimiento, MovimientoId, NaiveDate, PeriodoMensual, Presupuesto,
    PresupuestoId, ResumenFinanciero, SituacionActual, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::presupuesto_servicio::ServicioPresupuestos;
use gfp_dominio::servicios::resumen_servicio::ServicioResumen;

fn cuenta(id: i64, tipo: TipoCuenta, saldo: i64) -> Cuenta {
    Cuenta {
        id: CuentaId(id),
        nombre: format!("Cuenta {id}"),
        tipo,
        moneda: moneda_cop(),
        saldo,
    }
}

fn ingreso(fecha: NaiveDate, monto: i64) -> Movimiento {
    Movimiento {
        id: MovimientoId(1),
        fecha,
        monto: dinero(monto, moneda_cop()),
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
        moneda_cop(),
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
            moneda: moneda_usd(),
            ..cuenta(7, TipoCuenta::Banco, 12_345)
        },
    ];
    let hoy = fecha(2026, 3, 15);
    for mes in [1, 3] {
        let periodo = PeriodoMensual::nuevo(2026, mes).unwrap();
        let r =
            ServicioResumen::calcular(periodo, hoy, moneda_cop(), &cuentas, &[], &[]).unwrap();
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
        moneda_cop(),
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
            monto: dinero(500, moneda_usd()),
            ..ingreso(hoy, 500)
        },
        Movimiento {
            monto: dinero(900, moneda_usd()),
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
fn distribucion_de_gastos_agrupa_sin_categoria_e_incompatibles_y_coincide_con_presupuesto() {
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
        gasto(hoy, 5, Some(3)),  // categoría incompatible (entrada)
        gasto(hoy, 15, Some(99)), // categoría inexistente
        gasto(fecha(2026, 2, 28), 100, Some(1)),
    ];
    let r = ServicioResumen::calcular(
        periodo,
        hoy,
        moneda_cop(),
        &[],
        &categorias,
        &movimientos,
    )
    .unwrap();
    let p = ServicioPresupuestos::calcular_resumen_mensual(
        periodo,
        moneda_cop(),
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
    let r = ServicioResumen::calcular(
        periodo,
        fecha(2024, 4, 2),
        moneda_cop(),
        &[],
        &[],
        &movimientos,
    )
    .unwrap();
    assert_eq!(r.historico.map(|a| a.periodo.mes()), [10, 11, 12, 1, 2, 3]);
    assert_eq!(r.historico.map(|a| a.ingresos), [20, 0, 0, 0, 100, 150]);
    assert_eq!(r.comparacion.hasta_dia, None);
    assert_eq!(r.comparacion.variacion_ingresos(), Some(50.0));
}

#[test]
fn sin_base_no_hay_porcentajes_y_refleja_deficit_y_mejora() {
    let hoy = fecha(2026, 3, 31);
    let vacio = resumen(hoy, &[]);
    assert_eq!(vacio.balance_proyectado, 0);
    assert!(vacio.historico.iter().all(|a| a.ingresos == 0 && a.gastos == 0));

    let sin_ingresos = resumen(hoy, &[gasto(hoy, 150, None)]);
    assert_eq!(sin_ingresos.actividad().balance(), -150);
    assert_eq!(sin_ingresos.actividad().tasa_ahorro(), None);
    assert_eq!(sin_ingresos.comparacion.variacion_gastos(), None);
    assert_eq!(sin_ingresos.comparacion.variacion_balance(), None);

    // Reducir un déficit (-200 -> -100) se reporta como mejora positiva (+50%)
    let mejora_deficit = resumen(
        hoy,
        &[
            gasto(fecha(2026, 2, 15), 200, None),
            ingreso(hoy, 100),
            gasto(hoy, 200, None),
        ],
    );
    assert_eq!(mejora_deficit.actividad().tasa_ahorro(), Some(-100.0));
    assert_eq!(mejora_deficit.comparacion.variacion_balance(), Some(50.0));
}

#[test]
fn los_desbordamientos_no_producen_importes_incorrectos() {
    let hoy = fecha(2026, 3, 1);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let calcular = |cuentas: &[Cuenta], movimientos: &[Movimiento]| {
        ServicioResumen::calcular(periodo, hoy, moneda_cop(), cuentas, &[], movimientos)
    };
    assert_eq!(
        calcular(&[cuenta(1, TipoCuenta::TarjetaCredito, i64::MIN)], &[]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(&[], &[ingreso(hoy, i64::MAX), ingreso(hoy, 1)]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(
            &[],
            &[
                ingreso(hoy, i64::MAX),
                Movimiento {
                    estado: EstadoTransaccion::Pendiente,
                    ..ingreso(hoy, 1)
                },
            ],
        ),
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
        let r =
            ServicioResumen::calcular(periodo, hoy, moneda_cop(), &cuentas, &[], &[]).unwrap();
        assert_eq!(r.situacion.disponible, i64::MAX);
        assert_eq!(r.situacion.deudas, 50);
        assert_eq!(r.situacion.patrimonio, i64::MAX - 50);
    }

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
        moneda_cop(),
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
        ServicioResumen::calcular(
            periodo,
            hoy,
            moneda_cop(),
            &[],
            &[categoria_salida],
            &bajo_min,
        ),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}

#[test]
fn calcular_con_presupuesto_mantiene_paridad_y_aisla_errores_de_presupuesto() {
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
            monto: dinero(1_000, moneda_cop()),
        },
        Presupuesto {
            id: PresupuestoId(2),
            periodo,
            categoria_id: CategoriaId(3),
            monto: dinero(500, moneda_cop()),
        },
    ];
    let movimientos = [
        Movimiento {
            categoria_id: Some(CategoriaId(4)),
            ..ingreso(fecha(2024, 3, 10), 4_000)
        },
        Movimiento {
            categoria_id: Some(CategoriaId(1)), // categoría de salida en ingreso -> sin categoría
            ..ingreso(fecha(2024, 3, 20), 600)
        },
        gasto(fecha(2024, 3, 5), 700, Some(1)),
        gasto(fecha(2024, 3, 25), 300, Some(2)),
        Movimiento {
            estado: EstadoTransaccion::Pendiente,
            ..gasto(fecha(2024, 3, 29), 250, Some(1))
        },
        Movimiento {
            transaccion: ClasificacionTransaccion::Transferencia,
            estado: EstadoTransaccion::Pendiente,
            ..ingreso(fecha(2024, 3, 11), 888)
        },
    ];

    let r = ServicioResumen::calcular(
        periodo,
        hoy,
        moneda_cop(),
        &[],
        &categorias,
        &movimientos,
    )
    .unwrap();
    let p = ServicioPresupuestos::calcular_resumen_mensual(
        periodo,
        moneda_cop(),
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();
    let combinado = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        moneda_cop(),
        &[],
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();

    assert_eq!(combinado.financiero, r);
    assert_eq!(combinado.presupuesto, Ok(p.clone()));
    assert_eq!(r.actividad().ingresos, p.ingresos.real);
    assert_eq!(r.actividad().gastos, p.gastos.real);
    assert_eq!(p.ingresos.sin_categoria, 600);
    assert_eq!(r.movimientos_pendientes, 1);
    assert_eq!(r.movimientos_pendientes, p.movimientos_pendientes_excluidos);
    assert!(p.partidas.iter().any(|part| part.categoria.id == CategoriaId(3) && part.real == 0));

    // Un desbordamiento exclusivo de metas presupuestarias no invalida el resumen financiero
    let presupuestos_desbordados = [
        Presupuesto {
            id: PresupuestoId(10),
            periodo,
            categoria_id: CategoriaId(1),
            monto: dinero(i64::MAX, moneda_cop()),
        },
        Presupuesto {
            id: PresupuestoId(11),
            periodo,
            categoria_id: CategoriaId(2),
            monto: dinero(1, moneda_cop()),
        },
    ];
    let combinado_con_error = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        moneda_cop(),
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
}

#[test]
fn deuda_en_cuotas_permanece_visible_en_plazo_estipulado_y_descuenta_abonos() {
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

    // Compra en enero 2026 a 12 cuotas -> vigente hasta ene 2027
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
    let movimientos = [deuda.clone(), pago_feb.clone()];

    // Antes del inicio (dic 2025) y después del fin (feb 2027): no figura
    for (anio, mes) in [(2025, 12), (2027, 2)] {
        let r = ServicioResumen::calcular(
            PeriodoMensual::nuevo(anio, mes).unwrap(),
            fecha(anio, u32::from(mes), 15),
            moneda_cop(),
            &[],
            &[],
            &movimientos,
        )
        .unwrap();
        assert_eq!((r.por_pagar, r.movimientos_pendientes), (0, 0));
    }

    // Dentro del plazo (oct 2026) y último mes estipulado (ene 2027): descuenta abonos
    for (anio, mes) in [(2026, 10), (2027, 1)] {
        let r = ServicioResumen::calcular(
            PeriodoMensual::nuevo(anio, mes).unwrap(),
            fecha(anio, u32::from(mes), 15),
            moneda_cop(),
            &[],
            &[],
            &movimientos,
        )
        .unwrap();
        assert_eq!(r.por_pagar, 1_000_000);
        assert_eq!(r.movimientos_pendientes, 1);
        assert_eq!(r.actividad().gastos, 0);
    }

    // Deuda cubierta al 100% por abonos (aun marcada Pendiente): no suma ni incrementa cantidad
    let pago_saldo = Movimiento {
        id: MovimientoId(12),
        monto: dinero(1_000_000, moneda_cop()),
        ..pago_feb.clone()
    };
    let saldada = ServicioResumen::calcular(
        PeriodoMensual::nuevo(2026, 3).unwrap(),
        fecha(2026, 3, 15),
        moneda_cop(),
        &[],
        &[],
        &[deuda, pago_feb, pago_saldo],
    )
    .unwrap();
    assert_eq!((saldada.por_pagar, saldada.movimientos_pendientes), (0, 0));
}

#[test]
fn gastos_por_categoria_incluye_pendientes_del_mes_sin_duplicar_cuotas() {
    let hoy = fecha(2026, 12, 19);
    let periodo = PeriodoMensual::desde_fecha(hoy);
    let categorias = [
        Categoria {
            id: CategoriaId(1),
            nombre: "Renta".into(),
            tipo: DireccionFlujo::Salida,
        },
        Categoria {
            id: CategoriaId(2),
            nombre: "Tecnología".into(),
            tipo: DireccionFlujo::Salida,
        },
    ];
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
            monto: dinero(100, moneda_usd()),
            ..gasto(fecha(2026, 12, 12), 100, Some(2))
        },
    ];

    let combinado = ServicioResumen::calcular_con_presupuesto(
        periodo,
        hoy,
        moneda_cop(),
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

    // Mes con solo gastos pendientes: actividad real 0, pero la distribución refleja la deuda
    let r_solo_pendiente = ServicioResumen::calcular(
        periodo,
        hoy,
        moneda_cop(),
        &[],
        &categorias,
        &[deuda],
    )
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
