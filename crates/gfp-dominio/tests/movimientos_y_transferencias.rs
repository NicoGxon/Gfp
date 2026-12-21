mod common;

use common::{
    ContextoPrueba, dinero, fecha, moneda_cop, moneda_usd, solicitud_gasto, solicitud_ingreso,
    transferencia,
};
use gfp_dominio::entidades::{
    CategoriaId, ClasificacionTransaccion, CuentaId, DireccionFlujo, EstadoTransaccion,
    MovimientoId, ProgresoDeuda, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};

// ============================================================
// REGISTRO DE MOVIMIENTOS
// ============================================================

#[test]
fn registrar_entrada_y_salida_actualiza_saldo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let ingreso = ctx
        .registrar(solicitud_ingreso(ctx.cta_banco, fecha(2026, 12, 10), 50_000))
        .unwrap();
    assert_eq!(ingreso.tipo, DireccionFlujo::Entrada);
    assert_eq!(ctx.saldo(ctx.cta_banco), 150_000);

    let gasto = ctx
        .registrar(solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 3_500))
        .unwrap();
    assert_eq!(gasto.tipo, DireccionFlujo::Salida);
    assert_eq!(ctx.saldo(ctx.cta_banco), 146_500);
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&ctx.movimientos, ctx.cta_banco)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn registrar_pendiente_en_cuenta_normal_no_modifica_saldo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let mut sol = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 11), 10_000);
    sol.estado = EstadoTransaccion::Pendiente;
    let mov = ctx.registrar(sol).unwrap();

    assert_eq!(mov.estado, EstadoTransaccion::Pendiente);
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
}

#[test]
fn registrar_movimiento_valida_monto_cuenta_moneda_saldo_y_overflow() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    // Monto <= 0
    assert_eq!(
        ctx.registrar(solicitud_ingreso(ctx.cta_banco, fecha(2026, 12, 10), 0)),
        Err(ErrorFinanzas::MontoInvalido(0))
    );

    // Cuenta inexistente
    assert_eq!(
        ctx.registrar(solicitud_gasto(CuentaId(999), fecha(2026, 12, 10), 1_000)),
        Err(ErrorFinanzas::CuentaNoEncontrada(CuentaId(999)))
    );

    // Moneda incompatible (incluso en pendiente)
    let mut sol_cop = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 50_000);
    sol_cop.monto = dinero(50_000, moneda_cop());
    sol_cop.estado = EstadoTransaccion::Pendiente;
    assert_eq!(
        ctx.registrar(sol_cop),
        Err(ErrorFinanzas::MonedaIncompatible {
            esperada: "USD".into(),
            recibida: "COP".into(),
        })
    );

    // Saldo insuficiente en efectivo (no altera el saldo)
    assert_eq!(
        ctx.registrar(solicitud_gasto(ctx.cta_efectivo, fecha(2026, 12, 10), 99_999)),
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: ctx.cta_efectivo,
            saldo_actual: 20_000,
            monto_requerido: 99_999,
        })
    );
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 20_000);

    // Desbordamiento en saldo máximo
    let cta_max = ctx.crear_cuenta("Límite", TipoCuenta::Banco, moneda_usd(), i64::MAX);
    assert_eq!(
        ctx.registrar(solicitud_ingreso(cta_max.id, fecha(2026, 12, 10), 1)),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}

#[test]
fn tarjeta_credito_permite_saldo_negativo_hasta_limite_minimo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ctx.crear_tarjeta_usd("Visa", 0);

    ctx.registrar(solicitud_gasto(visa.id, fecha(2026, 12, 10), 15_000))
        .unwrap();
    assert_eq!(ctx.saldo(visa.id), -15_000);

    let limite = ctx.crear_tarjeta_usd("Límite Min", -i64::MAX);
    ctx.registrar(solicitud_gasto(limite.id, fecha(2026, 12, 10), 1))
        .unwrap();
    assert_eq!(ctx.saldo(limite.id), i64::MIN);
    assert_eq!(
        ctx.registrar(solicitud_gasto(limite.id, fecha(2026, 12, 10), 1)),
        Err(ErrorFinanzas::DesbordamientoMonto)
    );
}

#[test]
fn registrar_movimiento_valida_categoria_inexistente_e_incompatible() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let salario = ctx.crear_categoria("Salario", DireccionFlujo::Entrada);

    let mut sol_inexistente = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 5_000);
    sol_inexistente.categoria_id = Some(CategoriaId(999));
    assert_eq!(
        ctx.registrar(sol_inexistente),
        Err(ErrorFinanzas::CategoriaNoEncontrada(CategoriaId(999)))
    );

    let mut sol_incompatible = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 5_000);
    sol_incompatible.categoria_id = Some(salario.id);
    assert_eq!(
        ctx.registrar(sol_incompatible),
        Err(ErrorFinanzas::CategoriaIncompatible {
            categoria_id: salario.id,
            esperado: DireccionFlujo::Entrada,
            recibido: DireccionFlujo::Salida,
        })
    );
}

// ============================================================
// ACTUALIZACIÓN Y ELIMINACIÓN DE MOVIMIENTOS
// ============================================================

#[test]
fn actualizar_movimiento_en_misma_cuenta_recalcula_saldo_y_estado() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    // Comienza pendiente (saldo intacto: 100_000)
    let mut sol = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 15_000);
    sol.estado = EstadoTransaccion::Pendiente;
    let mov = ctx.registrar(sol).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);

    // Pasa a completado con nuevo monto en la misma cuenta -> 100_000 - 25_000 = 75_000
    let mut sol_comp = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 11), 25_000);
    sol_comp.descripcion = "Confirmado".into();
    let actualizado = ServicioMovimientos::actualizar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        mov.id,
        sol_comp,
    )
    .unwrap();
    assert_eq!(actualizado.estado, EstadoTransaccion::Completado);
    assert_eq!(actualizado.descripcion, "Confirmado");
    assert_eq!(ctx.saldo(ctx.cta_banco), 75_000);

    // Vuelve a pendiente en la misma cuenta -> revierte a 100_000
    let mut sol_pend = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 11), 25_000);
    sol_pend.estado = EstadoTransaccion::Pendiente;
    ServicioMovimientos::actualizar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        mov.id,
        sol_pend,
    )
    .unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
}

#[test]
fn actualizar_movimiento_cambiando_cuenta_revierte_y_aplica_saldos() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let mov = ctx
        .registrar(solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 20_000))
        .unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 80_000);

    let mut sol_nueva = solicitud_gasto(ctx.cta_efectivo, fecha(2026, 12, 11), 5_000);
    sol_nueva.descripcion = "Cena corregida".into();
    let actualizado = ServicioMovimientos::actualizar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        mov.id,
        sol_nueva,
    )
    .unwrap();

    assert_eq!(actualizado.descripcion, "Cena corregida");
    assert_eq!(actualizado.cuenta_id, ctx.cta_efectivo);
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 15_000);
}

#[test]
fn actualizar_y_eliminar_movimiento_invalido_o_inexistente_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let fantasma = MovimientoId(999);

    assert_eq!(
        ServicioMovimientos::actualizar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            fantasma,
            solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 0),
        ),
        Err(ErrorFinanzas::MontoInvalido(0))
    );
    assert_eq!(
        ServicioMovimientos::actualizar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            fantasma,
            solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 1_000),
        ),
        Err(ErrorFinanzas::MovimientoNoEncontrado(fantasma))
    );
    assert_eq!(
        ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, fantasma),
        Err(ErrorFinanzas::MovimientoNoEncontrado(fantasma))
    );
}

#[test]
fn eliminar_movimiento_revierte_saldo_solo_cuando_lo_afecto() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let completado = ctx
        .registrar(solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 10), 15_000))
        .unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 85_000);

    let mut sol_pend = solicitud_gasto(ctx.cta_banco, fecha(2026, 12, 11), 9_000);
    sol_pend.estado = EstadoTransaccion::Pendiente;
    let pendiente = ctx.registrar(sol_pend).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 85_000);

    // Eliminar pendiente no altera el saldo
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, pendiente.id).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 85_000);

    // Eliminar completado sí revierte el saldo
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, completado.id).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, completado.id)
        .unwrap()
        .is_none());
}

// ============================================================
// TRANSFERENCIAS
// ============================================================

#[test]
fn transferencia_exitosa_actualiza_saldos_vincula_y_formatea_descripcion() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    // Con descripción explícita
    let mut sol = transferencia(ctx.cta_banco, ctx.cta_efectivo, fecha(2026, 12, 10), 30_000);
    sol.descripcion = "  Retiro en cajero  ".into();
    let (salida, entrada) = ctx.transferir(sol).unwrap();

    assert_eq!(ctx.saldo(ctx.cta_banco), 70_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 50_000);
    assert_eq!(salida.transaccion, ClasificacionTransaccion::Transferencia);
    assert_eq!(salida.tipo, DireccionFlujo::Salida);
    assert_eq!(salida.movimiento_asociado_id, Some(entrada.id));
    assert_eq!(salida.descripcion, "Transferencia hacia Billetera: Retiro en cajero");

    assert_eq!(entrada.transaccion, ClasificacionTransaccion::Transferencia);
    assert_eq!(entrada.tipo, DireccionFlujo::Entrada);
    assert_eq!(entrada.movimiento_asociado_id, Some(salida.id));
    assert_eq!(
        entrada.descripcion,
        "Transferencia desde Cuenta Nómina: Retiro en cajero"
    );

    // Con descripción vacía
    let (sal_vacia, ent_vacia) = ctx
        .transferir(transferencia(
            ctx.cta_banco,
            ctx.cta_efectivo,
            fecha(2026, 12, 11),
            5_000,
        ))
        .unwrap();
    assert_eq!(sal_vacia.descripcion, "Transferencia hacia Billetera");
    assert_eq!(ent_vacia.descripcion, "Transferencia desde Cuenta Nómina");

    // Aporte y retiro con cuenta de inversión usan descripciones específicas
    let fondo = ctx.crear_cuenta("Fondo S&P 500", TipoCuenta::Inversion, moneda_usd(), 0);

    let mut sol_aporte = transferencia(ctx.cta_banco, fondo.id, fecha(2026, 12, 12), 20_000);
    sol_aporte.descripcion = "  Aporte mensual  ".into();
    let (sal_ap, ent_ap) = ctx.transferir(sol_aporte).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 45_000);
    assert_eq!(ctx.saldo(fondo.id), 20_000);
    assert_eq!(sal_ap.descripcion, "Inversión en Fondo S&P 500: Aporte mensual");
    assert_eq!(ent_ap.descripcion, "Aporte desde Cuenta Nómina: Aporte mensual");

    let (sal_ap_vacio, ent_ap_vacio) = ctx
        .transferir(transferencia(
            ctx.cta_banco,
            fondo.id,
            fecha(2026, 12, 13),
            5_000,
        ))
        .unwrap();
    assert_eq!(sal_ap_vacio.descripcion, "Inversión en Fondo S&P 500");
    assert_eq!(ent_ap_vacio.descripcion, "Aporte desde Cuenta Nómina");

    let mut sol_retiro = transferencia(fondo.id, ctx.cta_efectivo, fecha(2026, 12, 14), 10_000);
    sol_retiro.descripcion = "  Rescate parcial  ".into();
    let (sal_ret, ent_ret) = ctx.transferir(sol_retiro).unwrap();
    assert_eq!(ctx.saldo(fondo.id), 15_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 65_000);
    assert_eq!(sal_ret.descripcion, "Retiro hacia Billetera: Rescate parcial");
    assert_eq!(ent_ret.descripcion, "Retiro desde Fondo S&P 500: Rescate parcial");

    let (sal_ret_vacio, ent_ret_vacio) = ctx
        .transferir(transferencia(
            fondo.id,
            ctx.cta_banco,
            fecha(2026, 12, 15),
            5_000,
        ))
        .unwrap();
    assert_eq!(sal_ret_vacio.descripcion, "Retiro hacia Cuenta Nómina");
    assert_eq!(ent_ret_vacio.descripcion, "Retiro desde Fondo S&P 500");

    // Transferencia entre dos cuentas de inversión conserva el formato estándar
    let otro_fondo = ctx.crear_cuenta("ETF Bonos", TipoCuenta::Inversion, moneda_usd(), 0);
    let mut sol_rebalanceo = transferencia(fondo.id, otro_fondo.id, fecha(2026, 12, 16), 4_000);
    sol_rebalanceo.descripcion = "  Rebalanceo  ".into();
    let (sal_reb, ent_reb) = ctx.transferir(sol_rebalanceo).unwrap();
    assert_eq!(ctx.saldo(fondo.id), 6_000);
    assert_eq!(ctx.saldo(otro_fondo.id), 4_000);
    assert_eq!(sal_reb.descripcion, "Transferencia hacia ETF Bonos: Rebalanceo");
    assert_eq!(
        ent_reb.descripcion,
        "Transferencia desde Fondo S&P 500: Rebalanceo"
    );

    let (sal_reb_vacio, ent_reb_vacio) = ctx
        .transferir(transferencia(
            fondo.id,
            otro_fondo.id,
            fecha(2026, 12, 17),
            1_000,
        ))
        .unwrap();
    assert_eq!(sal_reb_vacio.descripcion, "Transferencia hacia ETF Bonos");
    assert_eq!(
        ent_reb_vacio.descripcion,
        "Transferencia desde Fondo S&P 500"
    );
}

#[test]
fn transferencia_desde_tarjeta_credito_permite_saldo_negativo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ctx.crear_tarjeta_usd("Visa", 0);

    ctx.transferir(transferencia(
        visa.id,
        ctx.cta_efectivo,
        fecha(2026, 12, 10),
        10_000,
    ))
    .unwrap();

    assert_eq!(ctx.saldo(visa.id), -10_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 30_000);
}

#[test]
fn transferencia_valida_cuentas_monto_moneda_y_saldo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();
    let cta_cop = ctx.crear_cuenta("Cuenta Pesos", TipoCuenta::Banco, moneda_cop(), 500_000);

    // Misma cuenta
    assert_eq!(
        ctx.transferir(transferencia(
            ctx.cta_banco,
            ctx.cta_banco,
            fecha(2026, 12, 10),
            10_000,
        )),
        Err(ErrorFinanzas::MismaCuentaTransferencia(ctx.cta_banco))
    );

    // Monto inválido
    assert_eq!(
        ctx.transferir(transferencia(
            ctx.cta_banco,
            ctx.cta_efectivo,
            fecha(2026, 12, 10),
            0,
        )),
        Err(ErrorFinanzas::MontoInvalido(0))
    );

    // Cuenta inexistente
    assert_eq!(
        ctx.transferir(transferencia(
            ctx.cta_banco,
            CuentaId(999),
            fecha(2026, 12, 10),
            5_000,
        )),
        Err(ErrorFinanzas::CuentaNoEncontrada(CuentaId(999)))
    );

    // Monedas incompatibles (sin efectos secundarios)
    assert_eq!(
        ctx.transferir(transferencia(
            ctx.cta_banco,
            cta_cop.id,
            fecha(2026, 12, 10),
            10_000,
        )),
        Err(ErrorFinanzas::MonedaIncompatible {
            esperada: "USD".into(),
            recibida: "COP".into(),
        })
    );

    // Saldo insuficiente
    assert_eq!(
        ctx.transferir(transferencia(
            ctx.cta_efectivo,
            ctx.cta_banco,
            fecha(2026, 12, 10),
            50_000,
        )),
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: ctx.cta_efectivo,
            saldo_actual: 20_000,
            monto_requerido: 50_000,
        })
    );

    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 20_000);
    assert_eq!(ctx.saldo(cta_cop.id), 500_000);
    assert!(ServicioMovimientos::listar(&ctx.movimientos)
        .unwrap()
        .is_empty());
}

#[test]
fn eliminar_transferencia_revierte_ambos_saldos_desde_cualquier_lado() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    // Eliminar desde el movimiento de salida
    let (sal1, ent1) = ctx
        .transferir(transferencia(
            ctx.cta_banco,
            ctx.cta_efectivo,
            fecha(2026, 12, 11),
            25_000,
        ))
        .unwrap();
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, sal1.id).unwrap();
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, sal1.id)
        .unwrap()
        .is_none());
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, ent1.id)
        .unwrap()
        .is_none());
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 20_000);

    // Eliminar desde el movimiento de entrada
    let (sal2, ent2) = ctx
        .transferir(transferencia(
            ctx.cta_banco,
            ctx.cta_efectivo,
            fecha(2026, 12, 12),
            10_000,
        ))
        .unwrap();
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, ent2.id).unwrap();
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, sal2.id)
        .unwrap()
        .is_none());
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, ent2.id)
        .unwrap()
        .is_none());
    assert_eq!(ctx.saldo(ctx.cta_banco), 100_000);
    assert_eq!(ctx.saldo(ctx.cta_efectivo), 20_000);
}

// ============================================================
// DEUDAS Y CUOTAS EN TARJETA DE CRÉDITO
// ============================================================

fn crear_deuda_visa(
    ctx: &mut ContextoPrueba,
    visa_id: CuentaId,
    monto: i64,
    cuotas: Option<u16>,
) -> gfp_dominio::entidades::Movimiento {
    let mut sol = solicitud_gasto(visa_id, fecha(2026, 1, 15), monto);
    sol.descripcion = "Laptop".into();
    sol.estado = EstadoTransaccion::Pendiente;
    sol.cuotas_totales = cuotas;
    ctx.registrar(sol).unwrap()
}

#[test]
fn deuda_pendiente_en_tarjeta_descuenta_saldo_y_revierte_al_eliminarse_sin_pagos() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ctx.crear_tarjeta_usd("Visa", 0);

    // Modelo B: gasto pendiente en tarjeta descuenta saldo de inmediato
    let deuda = crear_deuda_visa(&mut ctx, visa.id, 60_000, Some(3));
    assert_eq!(deuda.estado, EstadoTransaccion::Pendiente);
    assert_eq!(deuda.cuotas_totales, Some(3));
    assert_eq!(ctx.saldo(visa.id), -60_000);

    // Al eliminarla sin pagos vinculados, el saldo de la tarjeta se revierte
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, deuda.id).unwrap();
    assert_eq!(ctx.saldo(visa.id), 0);
}

#[test]
fn pagos_de_deuda_con_adelanto_y_reapertura_sincronizan_estado_y_saldos() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ctx.crear_tarjeta_usd("Visa", 0);
    let deuda = crear_deuda_visa(&mut ctx, visa.id, 60_000, Some(3));

    // Cuota 1 (20_000): reduce deuda, sigue pendiente
    let mut pago_1 = transferencia(ctx.cta_banco, visa.id, fecha(2026, 2, 10), 20_000);
    pago_1.deuda_id = Some(deuda.id);
    let (sal1, ent1) = ctx.transferir(pago_1).unwrap();
    assert_eq!(sal1.deuda_id, None);
    assert_eq!(ent1.deuda_id, Some(deuda.id));
    assert_eq!(ctx.saldo(ctx.cta_banco), 80_000);
    assert_eq!(ctx.saldo(visa.id), -40_000);

    let deuda_post_1 = ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda_post_1.estado, EstadoTransaccion::Pendiente);
    let pagos_1 = ServicioMovimientos::listar_por_deuda(&ctx.movimientos, deuda.id).unwrap();
    let prog_1 = ProgresoDeuda::calcular(&deuda_post_1, &pagos_1);
    assert_eq!(prog_1.monto_pagado, 20_000);
    assert_eq!(prog_1.saldo_pendiente, 40_000);
    assert_eq!(prog_1.cuotas_pagadas, 1);
    assert_eq!(prog_1.monto_cuota_sugerido(), 20_000);
    assert!(!prog_1.saldada());

    // Adelanto con excedente (50_000 sobre 40_000 pendientes): liquida la deuda y deja saldo a favor
    let mut pago_2 = transferencia(ctx.cta_banco, visa.id, fecha(2026, 3, 5), 50_000);
    pago_2.deuda_id = Some(deuda.id);
    let (sal2, _) = ctx.transferir(pago_2).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 30_000);
    assert_eq!(ctx.saldo(visa.id), 10_000);

    let deuda_saldada = ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda_saldada.estado, EstadoTransaccion::Completado);
    let pagos_2 = ServicioMovimientos::listar_por_deuda(&ctx.movimientos, deuda.id).unwrap();
    let prog_2 = ProgresoDeuda::calcular(&deuda_saldada, &pagos_2);
    assert_eq!(prog_2.monto_pagado, 70_000);
    assert_eq!(prog_2.saldo_pendiente, 0);
    assert_eq!(prog_2.excedente, 10_000);
    assert!(prog_2.saldada());

    // Eliminar el segundo pago (desde salida) revierte saldos y reabre la deuda
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, sal2.id).unwrap();
    assert_eq!(ctx.saldo(ctx.cta_banco), 80_000);
    assert_eq!(ctx.saldo(visa.id), -40_000);
    assert_eq!(
        ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
            .unwrap()
            .unwrap()
            .estado,
        EstadoTransaccion::Pendiente
    );
}

#[test]
fn deuda_con_pagos_bloquea_cambios_estructurales_pero_sincroniza_edicion_de_monto() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ctx.crear_tarjeta_usd("Visa", 0);
    let deuda = crear_deuda_visa(&mut ctx, visa.id, 60_000, Some(3));

    let mut pago = transferencia(ctx.cta_banco, visa.id, fecha(2026, 2, 10), 20_000);
    pago.deuda_id = Some(deuda.id);
    let (_, ent_pago) = ctx.transferir(pago).unwrap();

    // No se puede eliminar ni cambiar de cuenta la deuda con pagos vinculados
    assert_eq!(
        ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, deuda.id),
        Err(ErrorFinanzas::DeudaConPagosVinculados(deuda.id))
    );
    assert_eq!(
        ServicioMovimientos::actualizar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            deuda.id,
            solicitud_gasto(ctx.cta_banco, fecha(2026, 1, 15), 60_000),
        ),
        Err(ErrorFinanzas::DeudaConPagosVinculados(deuda.id))
    );

    // Editar el monto de la deuda a 20_000 (igual a lo ya pagado) la marca Completado
    let mut sol_reducida = solicitud_gasto(visa.id, fecha(2026, 1, 15), 20_000);
    sol_reducida.estado = EstadoTransaccion::Pendiente;
    sol_reducida.cuotas_totales = Some(1);
    let deuda_editada = ServicioMovimientos::actualizar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        deuda.id,
        sol_reducida,
    )
    .unwrap();
    assert_eq!(deuda_editada.estado, EstadoTransaccion::Completado);
    assert_eq!(ctx.saldo(visa.id), 0);

    // Editar un pago vinculado impide cambiar de cuenta o dejar de ser transferencia de entrada
    assert_eq!(
        ServicioMovimientos::actualizar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            ent_pago.id,
            SolicitudMovimiento {
                cuenta_id: ctx.cta_efectivo,
                transaccion: ClasificacionTransaccion::Transferencia,
                tipo: DireccionFlujo::Entrada,
                ..solicitud_ingreso(ctx.cta_efectivo, fecha(2026, 2, 10), 20_000)
            },
        ),
        Err(ErrorFinanzas::DeudaCuentaIncompatible {
            deuda_id: deuda.id,
            esperada: visa.id,
            recibida: ctx.cta_efectivo,
        })
    );
    assert_eq!(
        ServicioMovimientos::actualizar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            ent_pago.id,
            solicitud_gasto(visa.id, fecha(2026, 2, 10), 20_000),
        ),
        Err(ErrorFinanzas::DeudaNoElegible(deuda.id))
    );

    // Reducir el monto del pago vinculado reabre la deuda
    let pago_reducido = SolicitudMovimiento {
        cuenta_id: visa.id,
        transaccion: ClasificacionTransaccion::Transferencia,
        tipo: DireccionFlujo::Entrada,
        ..solicitud_ingreso(visa.id, fecha(2026, 2, 10), 10_000)
    };
    ServicioMovimientos::actualizar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        ent_pago.id,
        pago_reducido,
    )
    .unwrap();
    assert_eq!(
        ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
            .unwrap()
            .unwrap()
            .estado,
        EstadoTransaccion::Pendiente
    );
}

#[test]
fn validaciones_de_cuotas_y_vinculacion_solo_en_tarjetas() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ctx.crear_tarjeta_usd("Visa", 0);
    let master = ctx.crear_tarjeta_usd("Master", 0);

    // Cuotas = 0 falla
    let mut sol_cero = solicitud_gasto(visa.id, fecha(2026, 1, 10), 10_000);
    sol_cero.estado = EstadoTransaccion::Pendiente;
    sol_cero.cuotas_totales = Some(0);
    assert_eq!(ctx.registrar(sol_cero), Err(ErrorFinanzas::CuotasInvalidas(0)));

    // Cuotas en cuenta bancaria falla
    let mut sol_banco = solicitud_gasto(ctx.cta_banco, fecha(2026, 1, 10), 10_000);
    sol_banco.estado = EstadoTransaccion::Pendiente;
    sol_banco.cuotas_totales = Some(3);
    assert_eq!(
        ctx.registrar(sol_banco),
        Err(ErrorFinanzas::CuotasSoloEnTarjetaCredito)
    );

    // Transferencia con deuda hacia cuenta que no es tarjeta falla
    let mut sol_efec = solicitud_gasto(ctx.cta_efectivo, fecha(2026, 1, 10), 5_000);
    sol_efec.estado = EstadoTransaccion::Pendiente;
    let gasto_efec = ctx.registrar(sol_efec).unwrap();
    let mut pago_efec = transferencia(ctx.cta_banco, ctx.cta_efectivo, fecha(2026, 1, 11), 5_000);
    pago_efec.deuda_id = Some(gasto_efec.id);
    assert_eq!(
        ctx.transferir(pago_efec),
        Err(ErrorFinanzas::DeudaNoElegible(gasto_efec.id))
    );

    // Deuda inexistente en tarjeta destino
    let mut pago_inexistente = transferencia(ctx.cta_banco, visa.id, fecha(2026, 1, 11), 5_000);
    pago_inexistente.deuda_id = Some(MovimientoId(999));
    assert_eq!(
        ctx.transferir(pago_inexistente),
        Err(ErrorFinanzas::MovimientoNoEncontrado(MovimientoId(999)))
    );

    // Gasto ya completado en tarjeta no es deuda elegible
    let gasto_completado = ctx
        .registrar(solicitud_gasto(visa.id, fecha(2026, 1, 11), 8_000))
        .unwrap();
    let mut pago_completado = transferencia(ctx.cta_banco, visa.id, fecha(2026, 1, 12), 8_000);
    pago_completado.deuda_id = Some(gasto_completado.id);
    assert_eq!(
        ctx.transferir(pago_completado),
        Err(ErrorFinanzas::DeudaNoElegible(gasto_completado.id))
    );

    // Deuda de Visa no puede pagarse transfiriendo a Master
    let deuda_visa = crear_deuda_visa(&mut ctx, visa.id, 12_000, Some(2));
    let mut pago_master = transferencia(ctx.cta_banco, master.id, fecha(2026, 1, 15), 6_000);
    pago_master.deuda_id = Some(deuda_visa.id);
    assert_eq!(
        ctx.transferir(pago_master),
        Err(ErrorFinanzas::DeudaCuentaIncompatible {
            deuda_id: deuda_visa.id,
            esperada: visa.id,
            recibida: master.id,
        })
    );
}
