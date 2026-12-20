mod common;

use common::{
    ContextoPrueba, dinero, fecha, moneda_cop, moneda_usd, solicitud_gasto, solicitud_ingreso,
    transferencia,
};
use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, CuentaId, DireccionFlujo,
    EstadoEjecucionPresupuesto, EstadoTransaccion, Movimiento, MovimientoId, PeriodoMensual,
    Presupuesto, PresupuestoId, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioPresupuestos;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::ServicioMovimientos;
use gfp_dominio::servicios::presupuesto_servicio::{
    ResultadoCopiaPresupuesto, ServicioPresupuestos, SolicitudPresupuesto,
};

fn sol_presupuesto(
    periodo: PeriodoMensual,
    categoria_id: CategoriaId,
    codigo_moneda: &str,
    monto: i64,
) -> SolicitudPresupuesto {
    SolicitudPresupuesto {
        periodo,
        categoria_id,
        codigo_moneda: codigo_moneda.into(),
        monto,
    }
}

#[test]
fn periodo_mensual_valida_y_navega_entre_meses() {
    assert_eq!(
        PeriodoMensual::nuevo(2026, 0),
        Err(ErrorFinanzas::PeriodoInvalido { anio: 2026, mes: 0 })
    );
    assert_eq!(
        PeriodoMensual::nuevo(2026, 13),
        Err(ErrorFinanzas::PeriodoInvalido { anio: 2026, mes: 13 })
    );

    let enero = PeriodoMensual::nuevo(2026, 1).unwrap();
    assert_eq!(enero.to_string(), "2026-01");
    assert_eq!(enero.mes_anterior(), PeriodoMensual::nuevo(2025, 12).unwrap());
    assert_eq!(enero.mes_siguiente(), PeriodoMensual::nuevo(2026, 2).unwrap());

    let diciembre = PeriodoMensual::nuevo(2026, 12).unwrap();
    assert_eq!(diciembre.mes_siguiente(), PeriodoMensual::nuevo(2027, 1).unwrap());
    assert_eq!(PeriodoMensual::desde_fecha(fecha(2026, 12, 15)), diciembre);
    assert!(diciembre.contiene_fecha(fecha(2026, 12, 1)));
    assert!(!diciembre.contiene_fecha(fecha(2026, 11, 30)));
}

#[test]
fn presupuesto_crear_definir_actualizar_y_eliminar() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();

    let comida = ctx.crear_categoria("Alimentación", DireccionFlujo::Salida);
    let salario = ctx.crear_categoria("Salario", DireccionFlujo::Entrada);
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    let p_comida = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, comida.id, "USD", 50_000),
    )
    .unwrap();
    assert_eq!(p_comida.monto.moneda.decimales, 2);

    // `definir` actualiza si ya existe y crea si no existe
    let p_actualizado = ServicioPresupuestos::definir(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, comida.id, "USD", 55_000),
    )
    .unwrap();
    assert_eq!(p_actualizado.id, p_comida.id);
    assert_eq!(p_actualizado.monto.monto, 55_000);

    let p_salario = ServicioPresupuestos::definir(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, salario.id, "USD", 300_000),
    )
    .unwrap();

    // Misma categoría en otra moneda sí es válida
    let p_comida_cop = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, comida.id, "COP", 1_200_000),
    )
    .unwrap();
    assert_eq!(p_comida_cop.monto.moneda.decimales, 0);

    assert_eq!(
        ServicioPresupuestos::listar_por_periodo(&ctx.presupuestos, dic)
            .unwrap()
            .len(),
        3
    );

    let p_editado =
        ServicioPresupuestos::actualizar(&mut ctx.presupuestos, p_salario.id, 320_000).unwrap();
    assert_eq!(p_editado.monto.monto, 320_000);

    ServicioPresupuestos::eliminar(&mut ctx.presupuestos, p_comida_cop.id).unwrap();
    assert!(ServicioPresupuestos::obtener(&ctx.presupuestos, p_comida_cop.id)
        .unwrap()
        .is_none());
}

#[test]
fn presupuesto_validaciones_de_entrada_y_duplicados() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let comida = ctx.crear_categoria("Alimentación", DireccionFlujo::Salida);
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            sol_presupuesto(dic, comida.id, "USD", 0),
        ),
        Err(ErrorFinanzas::MontoInvalido(0))
    );
    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            sol_presupuesto(dic, CategoriaId(999), "USD", 10_000),
        ),
        Err(ErrorFinanzas::CategoriaNoEncontrada(CategoriaId(999)))
    );
    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            sol_presupuesto(dic, comida.id, "EUR", 10_000),
        ),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".into()))
    );

    let creado = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, comida.id, "USD", 50_000),
    )
    .unwrap();

    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            sol_presupuesto(dic, comida.id, "USD", 60_000),
        ),
        Err(ErrorFinanzas::PresupuestoDuplicado {
            periodo: dic,
            categoria_id: comida.id,
            moneda_codigo: "USD".into(),
        })
    );
    assert_eq!(
        ServicioPresupuestos::actualizar(&mut ctx.presupuestos, creado.id, -5),
        Err(ErrorFinanzas::MontoInvalido(-5))
    );
    assert_eq!(
        ServicioPresupuestos::actualizar(&mut ctx.presupuestos, PresupuestoId(999), 100),
        Err(ErrorFinanzas::PresupuestoNoEncontrado(PresupuestoId(999)))
    );
    assert_eq!(
        ServicioPresupuestos::eliminar(&mut ctx.presupuestos, PresupuestoId(999)),
        Err(ErrorFinanzas::PresupuestoNoEncontrado(PresupuestoId(999)))
    );
}

#[test]
fn copiar_mes_conserva_ajustes_del_destino_filtra_moneda_y_valida_errores() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();

    let comida = ctx.crear_categoria("Alimentación", DireccionFlujo::Salida);
    let transporte = ctx.crear_categoria("Transporte", DireccionFlujo::Salida);
    let salario = ctx.crear_categoria("Salario", DireccionFlujo::Entrada);

    let nov = PeriodoMensual::nuevo(2026, 11).unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    // Noviembre: 3 partidas en USD + 1 en COP
    for (cat_id, moneda, monto) in [
        (comida.id, "USD", 50_000),
        (transporte.id, "USD", 20_000),
        (salario.id, "USD", 300_000),
        (comida.id, "COP", 800_000),
    ] {
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            sol_presupuesto(nov, cat_id, moneda, monto),
        )
        .unwrap();
    }

    // Ajuste previo del usuario en diciembre para Alimentación
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, comida.id, "USD", 65_000),
    )
    .unwrap();

    assert_eq!(
        ServicioPresupuestos::copiar_mes(&mut ctx.presupuestos, &ctx.monedas, dic, dic, "USD"),
        Err(ErrorFinanzas::MismoPeriodoCopia(dic))
    );
    assert_eq!(
        ServicioPresupuestos::copiar_mes(&mut ctx.presupuestos, &ctx.monedas, nov, dic, "EUR"),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".into()))
    );

    let resultado =
        ServicioPresupuestos::copiar_mes(&mut ctx.presupuestos, &ctx.monedas, nov, dic, "USD")
            .unwrap();
    assert_eq!(
        resultado,
        ResultadoCopiaPresupuesto {
            copiados: 2,
            omitidos: 1,
        }
    );

    let dic_comida = ctx
        .presupuestos
        .obtener_por_clave(dic, comida.id, "USD")
        .unwrap()
        .unwrap();
    assert_eq!(dic_comida.monto.monto, 65_000);

    let dic_transporte = ctx
        .presupuestos
        .obtener_por_clave(dic, transporte.id, "USD")
        .unwrap()
        .unwrap();
    assert_eq!(dic_transporte.monto.monto, 20_000);
    assert!(ctx
        .presupuestos
        .obtener_por_clave(dic, comida.id, "COP")
        .unwrap()
        .is_none());

    // Editar diciembre no modifica noviembre
    ServicioPresupuestos::actualizar(&mut ctx.presupuestos, dic_transporte.id, 25_000).unwrap();
    assert_eq!(
        ctx.presupuestos
            .obtener_por_clave(nov, transporte.id, "USD")
            .unwrap()
            .unwrap()
            .monto
            .monto,
        20_000
    );
}

#[test]
fn presupuesto_protege_eliminacion_de_categoria_y_moneda() {
    let mut ctx = ContextoPrueba::vacio();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();
    let comida = ctx.crear_categoria("Alimentación", DireccionFlujo::Salida);
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    let presupuesto = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        sol_presupuesto(dic, comida.id, "COP", 900_000),
    )
    .unwrap();

    assert_eq!(
        ServicioCategorias::eliminar(
            &mut ctx.categorias,
            &ctx.movimientos,
            &ctx.presupuestos,
            comida.id,
        ),
        Err(ErrorFinanzas::CategoriaEnUso(comida.id))
    );
    assert_eq!(
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP"),
        Err(ErrorFinanzas::MonedaEnUso("COP".into()))
    );
    assert_eq!(
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP", 2),
        Err(ErrorFinanzas::DecimalesMonedaEnUso("COP".into()))
    );

    // Al eliminar el presupuesto, la categoría y la moneda quedan libres
    ServicioPresupuestos::eliminar(&mut ctx.presupuestos, presupuesto.id).unwrap();
    ServicioCategorias::eliminar(
        &mut ctx.categorias,
        &ctx.movimientos,
        &ctx.presupuestos,
        comida.id,
    )
    .unwrap();
    ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP").unwrap();
}

#[test]
fn resumen_mensual_cruza_ingresos_gastos_pendientes_y_ordena_partidas() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let usd = moneda_usd();
    let cop = moneda_cop();
    ServicioMonedas::crear(&mut ctx.monedas, cop.clone()).unwrap();
    let cta_cop = ctx.crear_cuenta("Banco COP", TipoCuenta::Banco, cop.clone(), 5_000_000);

    let salario = ctx.crear_categoria("Salario", DireccionFlujo::Entrada);
    let comida = ctx.crear_categoria("Alimentación", DireccionFlujo::Salida);
    let transporte = ctx.crear_categoria("Transporte", DireccionFlujo::Salida);
    let ocio = ctx.crear_categoria("Ocio", DireccionFlujo::Salida);
    let sin_actividad = ctx.crear_categoria("Salud", DireccionFlujo::Salida);

    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();
    for (cat_id, monto) in [(salario.id, 300_000), (comida.id, 50_000), (transporte.id, 20_000)] {
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            sol_presupuesto(dic, cat_id, "USD", monto),
        )
        .unwrap();
    }

    // Ingreso completado (320k sobre meta 300k)
    let mut ing = solicitud_ingreso(ctx.cta_banco, fecha(2026, 12, 1), 320_000);
    ing.categoria_id = Some(salario.id);
    ctx.registrar(ing).unwrap();

    // Gastos completados: Alimentación 60k (120%, Excedido), Transporte 18k (90%, Atención),
    // Ocio 5k (sin presupuesto), sin categoría 3k
    for (cta, cat, dia, monto) in [
        (ctx.cta_banco, Some(comida.id), 5, 60_000),
        (ctx.cta_efectivo, Some(transporte.id), 7, 18_000),
        (ctx.cta_banco, Some(ocio.id), 8, 5_000),
        (ctx.cta_banco, None, 9, 3_000),
    ] {
        let mut g = solicitud_gasto(cta, fecha(2026, 12, dia), monto);
        g.categoria_id = cat;
        ctx.registrar(g).unwrap();
    }

    // Pendiente en diciembre: excluido del real, contado aparte
    let mut pend = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 15_000);
    pend.categoria_id = Some(comida.id);
    pend.estado = EstadoTransaccion::Pendiente;
    ctx.registrar(pend).unwrap();

    // Transferencia, otro mes y otra moneda: ignorados
    ctx.transferir(transferencia(
        ctx.cta_banco,
        ctx.cta_efectivo,
        fecha(2026, 12, 11),
        25_000,
    ))
    .unwrap();
    let mut otro_mes = solicitud_gasto(ctx.cta_banco, fecha(2026, 11, 20), 99_000);
    otro_mes.categoria_id = Some(comida.id);
    ctx.registrar(otro_mes).unwrap();
    let mut otra_moneda = solicitud_gasto(cta_cop.id, fecha(2026, 12, 12), 200_000);
    otra_moneda.categoria_id = Some(comida.id);
    otra_moneda.monto = dinero(200_000, cop);
    ctx.registrar(otra_moneda).unwrap();

    let categorias = ServicioCategorias::listar(&ctx.categorias).unwrap();
    let presupuestos = ServicioPresupuestos::listar(&ctx.presupuestos).unwrap();
    let movimientos = ServicioMovimientos::listar(&ctx.movimientos).unwrap();

    let resumen = ServicioPresupuestos::calcular_resumen_mensual(
        dic,
        usd,
        &categorias,
        &presupuestos,
        &movimientos,
    )
    .unwrap();

    assert_eq!(resumen.ingresos.presupuestado, 300_000);
    assert_eq!(resumen.ingresos.real, 320_000);
    assert_eq!(resumen.ingresos.diferencia(&DireccionFlujo::Entrada), 20_000);
    assert_eq!(
        resumen.ingresos.estado(&DireccionFlujo::Entrada),
        EstadoEjecucionPresupuesto::EnRango
    );

    assert_eq!(resumen.gastos.presupuestado, 70_000);
    assert_eq!(resumen.gastos.real, 86_000);
    assert_eq!(resumen.gastos.sin_categoria, 3_000);
    assert_eq!(resumen.gastos.diferencia(&DireccionFlujo::Salida), -16_000);
    assert_eq!(
        resumen.gastos.estado(&DireccionFlujo::Salida),
        EstadoEjecucionPresupuesto::Excedido
    );

    assert_eq!(resumen.balance_presupuestado(), 230_000);
    assert_eq!(resumen.balance_real(), 234_000);
    assert_eq!(resumen.diferencia_balance(), Ok(4_000));
    assert_eq!(resumen.movimientos_pendientes_excluidos, 1);
    assert!(resumen.tiene_presupuestos());

    // Salud (sin presupuesto ni actividad) omitida; presupuestadas antes que sin presupuesto
    assert!(!resumen.partidas.iter().any(|p| p.categoria.id == sin_actividad.id));
    let nombres: Vec<&str> = resumen
        .partidas
        .iter()
        .map(|p| p.categoria.nombre.as_str())
        .collect();
    assert_eq!(nombres, vec!["Alimentación", "Salario", "Transporte", "Ocio"]);
    assert_eq!(resumen.partidas_por_flujo(&DireccionFlujo::Entrada).len(), 1);
    assert_eq!(resumen.partidas_por_flujo(&DireccionFlujo::Salida).len(), 3);

    let p_comida = resumen
        .partidas
        .iter()
        .find(|p| p.categoria.id == comida.id)
        .unwrap();
    assert!(p_comida.excedido());
    assert_eq!(p_comida.diferencia(), -10_000);
    assert_eq!(p_comida.porcentaje_ejecucion(), Some(120.0));
    assert_eq!(p_comida.estado(), EstadoEjecucionPresupuesto::Excedido);

    let p_transporte = resumen
        .partidas
        .iter()
        .find(|p| p.categoria.id == transporte.id)
        .unwrap();
    assert!(!p_transporte.excedido());
    assert_eq!(p_transporte.estado(), EstadoEjecucionPresupuesto::Atencion);

    let p_ocio = resumen
        .partidas
        .iter()
        .find(|p| p.categoria.id == ocio.id)
        .unwrap();
    assert!(!p_ocio.tiene_presupuesto());
    assert_eq!(p_ocio.porcentaje_ejecucion(), None);
    assert_eq!(p_ocio.estado(), EstadoEjecucionPresupuesto::SinPresupuesto);
}

#[test]
fn resumen_mensual_detecta_desbordamientos_montos_invalidos_y_diferencia_de_balances() {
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
    let mov = |monto, transaccion, tipo, categoria_id, estado| Movimiento {
        id: MovimientoId(1),
        fecha: hoy,
        monto: dinero(monto, moneda_cop()),
        cuenta_id: CuentaId(1),
        categoria_id,
        transaccion,
        tipo,
        descripcion: String::new(),
        estado,
        movimiento_asociado_id: None,
        deuda_id: None,
        cuotas_totales: None,
    };
    let gasto = |monto, cat: Option<i64>| {
        mov(
            monto,
            ClasificacionTransaccion::Gasto,
            DireccionFlujo::Salida,
            cat.map(CategoriaId),
            EstadoTransaccion::Completado,
        )
    };
    let ingreso = |monto, estado| {
        mov(
            monto,
            ClasificacionTransaccion::Ingreso,
            DireccionFlujo::Entrada,
            None,
            estado,
        )
    };
    let pres = |id, cat_id, monto| Presupuesto {
        id: PresupuestoId(id),
        periodo,
        categoria_id: CategoriaId(cat_id),
        monto: dinero(monto, moneda_cop()),
    };
    let calcular = |presupuestos: &[Presupuesto], movimientos: &[Movimiento]| {
        ServicioPresupuestos::calcular_resumen_mensual(
            periodo,
            moneda_cop(),
            &categorias,
            presupuestos,
            movimientos,
        )
    };

    // Desbordamiento en gasto por categoría, total y sin categoría
    assert_eq!(
        calcular(&[], &[gasto(i64::MAX, Some(1)), gasto(1, Some(1))]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(&[], &[gasto(i64::MAX, Some(1)), gasto(1, Some(2))]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
    assert_eq!(
        calcular(&[], &[gasto(i64::MAX, None), gasto(1, None)]),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    // Desbordamiento en totales presupuestados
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
        calcular(&[], &[gasto(0, Some(1))]),
        Err(ErrorFinanzas::MontoInvalido(0))
    );
    assert_eq!(
        calcular(&[], &[ingreso(-5, EstadoTransaccion::Pendiente)]),
        Err(ErrorFinanzas::MontoInvalido(-5))
    );
    assert_eq!(
        calcular(&[pres(1, 1, 0)], &[]),
        Err(ErrorFinanzas::MontoInvalido(0))
    );

    // Fronteras de diferencia_balance: +i64::MAX - (-i64::MAX) y -i64::MAX - (+i64::MAX)
    let positivo_extremo = calcular(
        &[pres(1, 1, i64::MAX)],
        &[ingreso(i64::MAX, EstadoTransaccion::Completado)],
    )
    .unwrap();
    assert_eq!(
        positivo_extremo.diferencia_balance(),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    let negativo_extremo =
        calcular(&[pres(3, 3, i64::MAX)], &[gasto(i64::MAX, Some(1))]).unwrap();
    assert_eq!(
        negativo_extremo.diferencia_balance(),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );

    let exacto_min = calcular(&[pres(3, 3, 1)], &[gasto(i64::MAX, Some(1))]).unwrap();
    assert_eq!(exacto_min.diferencia_balance(), Ok(i64::MIN));

    let bajo_min = calcular(&[pres(3, 3, 2)], &[gasto(i64::MAX, Some(1))]).unwrap();
    assert_eq!(
        bajo_min.diferencia_balance(),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}
