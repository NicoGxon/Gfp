mod common;

use common::{ContextoPrueba, fecha, moneda_cop, moneda_usd, solicitud_ingreso};
use gfp_dominio::entidades::{CategoriaId, CuentaId, DireccionFlujo, NuevaCuenta, TipoCuenta};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;

// ============================================================
// MONEDAS
// ============================================================

#[test]
fn moneda_ciclo_crear_actualizar_y_eliminar() {
    let mut ctx = ContextoPrueba::vacio();

    let cop = ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();
    assert_eq!(cop.codigo, "COP");
    assert_eq!(cop.decimales, 0);

    let actualizada =
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP", 2)
            .unwrap();
    assert_eq!(actualizada.decimales, 2);

    let eliminada =
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP")
            .unwrap();
    assert_eq!(eliminada.codigo, "COP");
    assert!(ServicioMonedas::obtener(&ctx.monedas, "COP").unwrap().is_none());
}

#[test]
fn moneda_duplicada_falla() {
    let mut ctx = ContextoPrueba::vacio();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()).unwrap();

    assert_eq!(
        ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()),
        Err(ErrorFinanzas::MonedaYaExiste("USD".into()))
    );
}

#[test]
fn moneda_en_uso_por_cuenta_bloquea_eliminacion_y_cambio_de_decimales() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    assert_eq!(
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "USD"),
        Err(ErrorFinanzas::MonedaEnUso("USD".into()))
    );
    assert_eq!(
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "USD", 0),
        Err(ErrorFinanzas::DecimalesMonedaEnUso("USD".into()))
    );
    assert_eq!(
        ServicioMonedas::obtener(&ctx.monedas, "USD")
            .unwrap()
            .unwrap()
            .decimales,
        2
    );

    // Conservar los mismos decimales sigue siendo válido
    let sin_cambio =
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "USD", 2)
            .unwrap();
    assert_eq!(sin_cambio.decimales, 2);
}

#[test]
fn moneda_inexistente_falla_al_actualizar_o_eliminar() {
    let mut ctx = ContextoPrueba::vacio();

    assert_eq!(
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "EUR", 2),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".into()))
    );
    assert_eq!(
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "EUR"),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".into()))
    );
}

// ============================================================
// CUENTAS
// ============================================================

#[test]
fn cuenta_ciclo_crear_actualizar_conservando_saldo_y_eliminar() {
    let mut ctx = ContextoPrueba::vacio();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()).unwrap();

    let creada = ctx.crear_cuenta("Ahorros", TipoCuenta::Banco, moneda_usd(), 50_000);

    let actualizada = ServicioCuentas::actualizar(
        &mut ctx.cuentas,
        creada.id,
        "Fondo de Inversión".into(),
        TipoCuenta::Inversion,
    )
    .unwrap();
    assert_eq!(actualizada.nombre, "Fondo de Inversión");
    assert_eq!(actualizada.tipo, TipoCuenta::Inversion);
    assert_eq!(actualizada.saldo, 50_000);

    let eliminada = ServicioCuentas::eliminar(&mut ctx.cuentas, creada.id).unwrap();
    assert_eq!(eliminada.id, creada.id);
    assert!(ServicioCuentas::obtener(&ctx.cuentas, creada.id).unwrap().is_none());
}

#[test]
fn cuenta_con_moneda_no_registrada_falla() {
    let mut ctx = ContextoPrueba::vacio();

    let res = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
            nombre: "Efectivo".into(),
            tipo: TipoCuenta::Efectivo,
            moneda: moneda_usd(),
            saldo: 0,
        },
    );
    assert_eq!(res, Err(ErrorFinanzas::MonedaNoEncontrada("USD".into())));
}

#[test]
fn cuenta_inexistente_falla_al_actualizar_o_eliminar() {
    let mut ctx = ContextoPrueba::vacio();
    let fantasma = CuentaId(999);

    assert_eq!(
        ServicioCuentas::actualizar(&mut ctx.cuentas, fantasma, "X".into(), TipoCuenta::Efectivo),
        Err(ErrorFinanzas::CuentaNoEncontrada(fantasma))
    );
    assert_eq!(
        ServicioCuentas::eliminar(&mut ctx.cuentas, fantasma),
        Err(ErrorFinanzas::CuentaNoEncontrada(fantasma))
    );
}

// ============================================================
// CATEGORÍAS
// ============================================================

#[test]
fn categoria_ciclo_crear_actualizar_y_eliminar() {
    let mut ctx = ContextoPrueba::vacio();
    let renta = ctx.crear_categoria("Renta", DireccionFlujo::Salida);

    let actualizada = ServicioCategorias::actualizar(
        &mut ctx.categorias,
        renta.id,
        "Vivienda y Renta".into(),
        DireccionFlujo::Salida,
    )
    .unwrap();
    assert_eq!(actualizada.nombre, "Vivienda y Renta");

    let eliminada = ServicioCategorias::eliminar(
        &mut ctx.categorias,
        &ctx.movimientos,
        &ctx.presupuestos,
        renta.id,
    )
    .unwrap();
    assert_eq!(eliminada.id, renta.id);
    assert!(ServicioCategorias::obtener(&ctx.categorias, renta.id)
        .unwrap()
        .is_none());
}

#[test]
fn categoria_inexistente_falla_al_actualizar_o_eliminar() {
    let mut ctx = ContextoPrueba::vacio();
    let fantasma = CategoriaId(999);

    assert_eq!(
        ServicioCategorias::actualizar(
            &mut ctx.categorias,
            fantasma,
            "X".into(),
            DireccionFlujo::Salida,
        ),
        Err(ErrorFinanzas::CategoriaNoEncontrada(fantasma))
    );
    assert_eq!(
        ServicioCategorias::eliminar(
            &mut ctx.categorias,
            &ctx.movimientos,
            &ctx.presupuestos,
            fantasma,
        ),
        Err(ErrorFinanzas::CategoriaNoEncontrada(fantasma))
    );
}

#[test]
fn categoria_en_uso_por_movimiento_no_se_elimina() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let salario = ctx.crear_categoria("Salario", DireccionFlujo::Entrada);

    let mut sol = solicitud_ingreso(ctx.cta_banco, fecha(2026, 12, 10), 200_000);
    sol.categoria_id = Some(salario.id);
    let mov = ctx.registrar(sol).unwrap();
    assert_eq!(mov.categoria_id, Some(salario.id));

    assert_eq!(
        ServicioCategorias::eliminar(
            &mut ctx.categorias,
            &ctx.movimientos,
            &ctx.presupuestos,
            salario.id,
        ),
        Err(ErrorFinanzas::CategoriaEnUso(salario.id))
    );
}
