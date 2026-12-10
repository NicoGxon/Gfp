use std::collections::HashMap;

use gfp_dominio::entidades::{
    Categoria, ClasificacionTransaccion, Cuenta, Dinero, DireccionFlujo, EstadoTransaccion, Moneda,
    Movimiento, NaiveDate, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::{
    RepositorioCategorias, RepositorioCuentas, RepositorioMonedas, RepositorioMovimientos,
};
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};
use gfp_dominio::servicios::transferencia_servicio::{
    ServicioTransferencias, SolicitudTransferencia,
};

// ============================================================
// FAKES EN MEMORIA (SOLO PARA TESTS)
// ============================================================

#[derive(Default)]
struct FakeRepoMonedas {
    monedas: HashMap<String, Moneda>,
}

impl RepositorioMonedas for FakeRepoMonedas {
    fn guardar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas> {
        self.monedas.insert(moneda.codigo.clone(), moneda.clone());
        Ok(moneda)
    }

    fn obtener(&self, codigo: &str) -> Result<Option<Moneda>, ErrorFinanzas> {
        Ok(self.monedas.get(codigo).cloned())
    }

    fn listar(&self) -> Result<Vec<Moneda>, ErrorFinanzas> {
        Ok(self.monedas.values().cloned().collect())
    }

    fn actualizar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas> {
        if !self.monedas.contains_key(&moneda.codigo) {
            return Err(ErrorFinanzas::MonedaNoEncontrada(moneda.codigo));
        }
        self.monedas.insert(moneda.codigo.clone(), moneda.clone());
        Ok(moneda)
    }

    fn eliminar(&mut self, codigo: &str) -> Result<Moneda, ErrorFinanzas> {
        self.monedas
            .remove(codigo)
            .ok_or_else(|| ErrorFinanzas::MonedaNoEncontrada(codigo.to_string()))
    }

    fn existe(&self, codigo: &str) -> Result<bool, ErrorFinanzas> {
        Ok(self.monedas.contains_key(codigo))
    }
}

#[derive(Default)]
struct FakeRepoCategorias {
    categorias: HashMap<String, Categoria>,
}

impl RepositorioCategorias for FakeRepoCategorias {
    fn guardar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas> {
        self.categorias
            .insert(categoria.id.clone(), categoria.clone());
        Ok(categoria)
    }

    fn obtener(&self, id: &str) -> Result<Option<Categoria>, ErrorFinanzas> {
        Ok(self.categorias.get(id).cloned())
    }

    fn listar(&self) -> Result<Vec<Categoria>, ErrorFinanzas> {
        Ok(self.categorias.values().cloned().collect())
    }

    fn actualizar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas> {
        if !self.categorias.contains_key(&categoria.id) {
            return Err(ErrorFinanzas::CategoriaNoEncontrada(categoria.id));
        }
        self.categorias
            .insert(categoria.id.clone(), categoria.clone());
        Ok(categoria)
    }

    fn eliminar(&mut self, id: &str) -> Result<Categoria, ErrorFinanzas> {
        self.categorias
            .remove(id)
            .ok_or_else(|| ErrorFinanzas::CategoriaNoEncontrada(id.to_string()))
    }

    fn existe(&self, id: &str) -> Result<bool, ErrorFinanzas> {
        Ok(self.categorias.contains_key(id))
    }
}

#[derive(Default)]
struct FakeRepoCuentas {
    cuentas: HashMap<String, Cuenta>,
}

impl RepositorioCuentas for FakeRepoCuentas {
    fn guardar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas> {
        self.cuentas.insert(cuenta.id.clone(), cuenta.clone());
        Ok(cuenta)
    }

    fn obtener(&self, id: &str) -> Result<Option<Cuenta>, ErrorFinanzas> {
        Ok(self.cuentas.get(id).cloned())
    }

    fn listar(&self) -> Result<Vec<Cuenta>, ErrorFinanzas> {
        Ok(self.cuentas.values().cloned().collect())
    }

    fn actualizar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas> {
        if !self.cuentas.contains_key(&cuenta.id) {
            return Err(ErrorFinanzas::CuentaNoEncontrada(cuenta.id));
        }
        self.cuentas.insert(cuenta.id.clone(), cuenta.clone());
        Ok(cuenta)
    }

    fn eliminar(&mut self, id: &str) -> Result<Cuenta, ErrorFinanzas> {
        self.cuentas
            .remove(id)
            .ok_or_else(|| ErrorFinanzas::CuentaNoEncontrada(id.to_string()))
    }

    fn existe(&self, id: &str) -> Result<bool, ErrorFinanzas> {
        Ok(self.cuentas.contains_key(id))
    }

    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas> {
        Ok(self
            .cuentas
            .values()
            .any(|cuenta| cuenta.moneda.codigo == codigo_moneda))
    }
}

#[derive(Default)]
struct FakeRepoMovimientos {
    movimientos: Vec<Movimiento>,
    contador: u64,
}

impl RepositorioMovimientos for FakeRepoMovimientos {
    fn siguiente_id(&mut self) -> Result<String, ErrorFinanzas> {
        self.contador += 1;
        Ok(format!("mov-{}", self.contador))
    }

    fn guardar(&mut self, movimiento: Movimiento) -> Result<Movimiento, ErrorFinanzas> {
        self.movimientos.push(movimiento.clone());
        Ok(movimiento)
    }

    fn listar(&self) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        Ok(self.movimientos.clone())
    }

    fn listar_por_cuenta(&self, cuenta_id: &str) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        Ok(self
            .movimientos
            .iter()
            .filter(|m| m.cuenta_id == cuenta_id)
            .cloned()
            .collect())
    }

    fn existe_con_categoria(&self, categoria_id: &str) -> Result<bool, ErrorFinanzas> {
        Ok(self
            .movimientos
            .iter()
            .any(|m| m.categoria_id.as_deref() == Some(categoria_id)))
    }
}

struct ContextoPrueba {
    monedas: FakeRepoMonedas,
    categorias: FakeRepoCategorias,
    cuentas: FakeRepoCuentas,
    movimientos: FakeRepoMovimientos,
}

impl ContextoPrueba {
    fn vacio() -> Self {
        Self {
            monedas: FakeRepoMonedas::default(),
            categorias: FakeRepoCategorias::default(),
            cuentas: FakeRepoCuentas::default(),
            movimientos: FakeRepoMovimientos::default(),
        }
    }

    fn con_cuentas_usd() -> Self {
        let mut ctx = Self::vacio();
        let usd = moneda_usd();
        ServicioMonedas::crear(&mut ctx.monedas, usd.clone()).unwrap();

        ServicioCuentas::crear(
            &mut ctx.cuentas,
            &ctx.monedas,
            Cuenta {
                id: "cta-banco".to_string(),
                nombre: "Cuenta Nómina".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 100_000, // 1000.00 USD en centavos
            },
        )
        .unwrap();

        ServicioCuentas::crear(
            &mut ctx.cuentas,
            &ctx.monedas,
            Cuenta {
                id: "cta-efectivo".to_string(),
                nombre: "Billetera".to_string(),
                tipo: TipoCuenta::Efectivo,
                moneda: usd,
                saldo: 20_000, // 200.00 USD en centavos
            },
        )
        .unwrap();

        ctx
    }
}

fn moneda_usd() -> Moneda {
    Moneda {
        codigo: "USD".to_string(),
        decimales: 2,
    }
}

fn moneda_cop() -> Moneda {
    Moneda {
        codigo: "COP".to_string(),
        decimales: 0,
    }
}

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).expect("fecha válida de prueba")
}

// ============================================================
// CRUD DE MONEDAS
// ============================================================

#[test]
fn crud_moneda_completo() {
    let mut ctx = ContextoPrueba::vacio();

    // Create
    let creada = ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()).unwrap();
    assert_eq!(creada.codigo, "USD");
    assert_eq!(creada.decimales, 2);

    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();

    // Read (obtener y listar)
    let obtenida = ServicioMonedas::obtener(&ctx.monedas, "USD")
        .unwrap()
        .unwrap();
    assert_eq!(obtenida, moneda_usd());
    assert_eq!(ServicioMonedas::listar(&ctx.monedas).unwrap().len(), 2);

    // Update
    let actualizada = ServicioMonedas::actualizar(&mut ctx.monedas, "COP", 2).unwrap();
    assert_eq!(actualizada.decimales, 2);
    assert_eq!(
        ServicioMonedas::obtener(&ctx.monedas, "COP")
            .unwrap()
            .unwrap()
            .decimales,
        2
    );

    // Delete
    let eliminada = ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, "COP").unwrap();
    assert_eq!(eliminada.codigo, "COP");
    assert!(ServicioMonedas::obtener(&ctx.monedas, "COP")
        .unwrap()
        .is_none());
    assert_eq!(ServicioMonedas::listar(&ctx.monedas).unwrap().len(), 1);
}

#[test]
fn crear_moneda_duplicada_falla() {
    let mut ctx = ContextoPrueba::vacio();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()).unwrap();

    let res = ServicioMonedas::crear(&mut ctx.monedas, moneda_usd());
    assert_eq!(res, Err(ErrorFinanzas::MonedaYaExiste("USD".to_string())));
}

#[test]
fn eliminar_moneda_en_uso_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, "USD");
    assert_eq!(res, Err(ErrorFinanzas::MonedaEnUso("USD".to_string())));
}

#[test]
fn actualizar_y_eliminar_moneda_inexistente_falla() {
    let mut ctx = ContextoPrueba::vacio();

    assert_eq!(
        ServicioMonedas::actualizar(&mut ctx.monedas, "EUR", 2),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".to_string()))
    );
    assert_eq!(
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, "EUR"),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".to_string()))
    );
}

// ============================================================
// CRUD DE CUENTAS
// ============================================================

#[test]
fn crud_cuenta_completo() {
    let mut ctx = ContextoPrueba::vacio();
    let usd = moneda_usd();
    ServicioMonedas::crear(&mut ctx.monedas, usd.clone()).unwrap();

    // Create
    let cuenta = Cuenta {
        id: "cta-1".to_string(),
        nombre: "Ahorros".to_string(),
        tipo: TipoCuenta::Banco,
        moneda: usd,
        saldo: 50_000,
    };
    let creada = ServicioCuentas::crear(&mut ctx.cuentas, &ctx.monedas, cuenta.clone()).unwrap();
    assert_eq!(creada, cuenta);

    // Read
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-1").unwrap(),
        Some(cuenta)
    );
    assert_eq!(ServicioCuentas::listar(&ctx.cuentas).unwrap().len(), 1);

    // Update
    let actualizada = ServicioCuentas::actualizar(
        &mut ctx.cuentas,
        "cta-1",
        "Fondo de Inversión".to_string(),
        TipoCuenta::Inversion,
    )
    .unwrap();
    assert_eq!(actualizada.nombre, "Fondo de Inversión");
    assert_eq!(actualizada.tipo, TipoCuenta::Inversion);
    assert_eq!(actualizada.saldo, 50_000);

    // Delete
    let eliminada = ServicioCuentas::eliminar(&mut ctx.cuentas, "cta-1").unwrap();
    assert_eq!(eliminada.id, "cta-1");
    assert!(ServicioCuentas::obtener(&ctx.cuentas, "cta-1")
        .unwrap()
        .is_none());
    assert!(ServicioCuentas::listar(&ctx.cuentas).unwrap().is_empty());
}

#[test]
fn crear_cuenta_con_moneda_no_registrada_falla() {
    let mut ctx = ContextoPrueba::vacio();

    let res = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        Cuenta {
            id: "cta-1".to_string(),
            nombre: "Efectivo".to_string(),
            tipo: TipoCuenta::Efectivo,
            moneda: moneda_usd(),
            saldo: 0,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::MonedaNoEncontrada("USD".to_string()))
    );
}

#[test]
fn crear_cuenta_duplicada_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        Cuenta {
            id: "cta-banco".to_string(),
            nombre: "Otra cuenta".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: moneda_usd(),
            saldo: 0,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::CuentaYaExiste("cta-banco".to_string()))
    );
}

#[test]
fn actualizar_y_eliminar_cuenta_inexistente_falla() {
    let mut ctx = ContextoPrueba::vacio();

    assert_eq!(
        ServicioCuentas::actualizar(
            &mut ctx.cuentas,
            "no-existe",
            "Nombre".to_string(),
            TipoCuenta::Efectivo,
        ),
        Err(ErrorFinanzas::CuentaNoEncontrada("no-existe".to_string()))
    );
    assert_eq!(
        ServicioCuentas::eliminar(&mut ctx.cuentas, "no-existe"),
        Err(ErrorFinanzas::CuentaNoEncontrada("no-existe".to_string()))
    );
}

// ============================================================
// SIMULAR REGISTROS DE MOVIMIENTOS
// ============================================================

#[test]
fn registrar_movimiento_entrada_y_salida_actualiza_saldo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    // Ingreso de 500.00 USD
    let mov_ingreso = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 50_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Pago de nómina".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    )
    .unwrap();

    assert_eq!(mov_ingreso.tipo, DireccionFlujo::Entrada);
    assert_eq!(mov_ingreso.cuenta_id, "cta-banco");
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-banco")
            .unwrap()
            .unwrap()
            .saldo,
        150_000
    );

    // Gasto de 35.00 USD
    let mov_gasto = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 3_500,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Supermercado".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    )
    .unwrap();

    assert_eq!(mov_gasto.tipo, DireccionFlujo::Salida);
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-banco")
            .unwrap()
            .unwrap()
            .saldo,
        146_500
    );
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&ctx.movimientos, "cta-banco")
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn registrar_movimiento_pendiente_no_modifica_saldo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let mov = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 11),
            monto: Dinero {
                monto: 10_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Pago programado de servicios".to_string(),
            estado: EstadoTransaccion::Pendiente,
        },
    )
    .unwrap();

    assert_eq!(mov.estado, EstadoTransaccion::Pendiente);
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-banco")
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioMovimientos::listar(&ctx.movimientos).unwrap().len(),
        1
    );
}

#[test]
fn registrar_movimiento_con_moneda_incompatible_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 50_000,
                moneda: moneda_cop(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Compra en otra moneda".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::MonedaIncompatible {
            esperada: "USD".to_string(),
            recibida: "COP".to_string(),
        })
    );
}

#[test]
fn registrar_movimiento_salida_con_saldo_insuficiente_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-efectivo".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 99_999,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Compra mayor al saldo".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: "cta-efectivo".to_string(),
            saldo_actual: 20_000,
            monto_requerido: 99_999,
        })
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-efectivo")
            .unwrap()
            .unwrap()
            .saldo,
        20_000
    );
}

#[test]
fn tarjeta_credito_permite_saldo_negativo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        Cuenta {
            id: "cta-tc".to_string(),
            nombre: "Visa".to_string(),
            tipo: TipoCuenta::TarjetaCredito,
            moneda: moneda_usd(),
            saldo: 0,
        },
    )
    .unwrap();

    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-tc".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 15_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Cena con tarjeta".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    )
    .unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-tc")
            .unwrap()
            .unwrap()
            .saldo,
        -15_000
    );
}

#[test]
fn registrar_movimiento_con_monto_invalido_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 0,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Monto cero".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    );

    assert_eq!(res, Err(ErrorFinanzas::MontoInvalido(0)));
}

#[test]
fn registrar_movimiento_con_desbordamiento_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        Cuenta {
            id: "cta-max".to_string(),
            nombre: "Límite".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: moneda_usd(),
            saldo: i64::MAX,
        },
    )
    .unwrap();

    let res = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-max".to_string(),
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 1,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Overflow".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    );

    assert_eq!(res, Err(ErrorFinanzas::DesbordamientoMonto));
}

// ============================================================
// MOVIMIENTOS ENTRE CUENTAS (TRANSFERENCIAS)
// ============================================================

#[test]
fn transferencia_entre_cuentas_exitosa() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let (salida, entrada) = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: "cta-banco".to_string(),
            destino_id: "cta-efectivo".to_string(),
            fecha: fecha(2026, 12, 10),
            monto: 30_000,
            descripcion: "Retiro en cajero".to_string(),
        },
    )
    .unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-banco")
            .unwrap()
            .unwrap()
            .saldo,
        70_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-efectivo")
            .unwrap()
            .unwrap()
            .saldo,
        50_000
    );

    assert_eq!(salida.transaccion, ClasificacionTransaccion::Transferencia);
    assert_eq!(salida.tipo, DireccionFlujo::Salida);
    assert_eq!(salida.cuenta_id, "cta-banco");
    assert_eq!(salida.monto.monto, 30_000);

    assert_eq!(entrada.transaccion, ClasificacionTransaccion::Transferencia);
    assert_eq!(entrada.tipo, DireccionFlujo::Entrada);
    assert_eq!(entrada.cuenta_id, "cta-efectivo");
    assert_eq!(entrada.monto.monto, 30_000);

    assert_eq!(
        ServicioMovimientos::listar(&ctx.movimientos).unwrap().len(),
        2
    );
}

#[test]
fn transferencia_a_la_misma_cuenta_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: "cta-banco".to_string(),
            destino_id: "cta-banco".to_string(),
            fecha: fecha(2026, 12, 10),
            monto: 10_000,
            descripcion: "Auto-transferencia".to_string(),
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::MismaCuentaTransferencia(
            "cta-banco".to_string()
        ))
    );
}

#[test]
fn transferencia_con_monedas_diferentes_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let cop = moneda_cop();
    ServicioMonedas::crear(&mut ctx.monedas, cop.clone()).unwrap();
    ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        Cuenta {
            id: "cta-cop".to_string(),
            nombre: "Cuenta Pesos".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: cop,
            saldo: 500_000,
        },
    )
    .unwrap();

    let res = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: "cta-banco".to_string(),
            destino_id: "cta-cop".to_string(),
            fecha: fecha(2026, 12, 10),
            monto: 10_000,
            descripcion: "Intento entre monedas distintas".to_string(),
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::MonedaIncompatible {
            esperada: "USD".to_string(),
            recibida: "COP".to_string(),
        })
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-banco")
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-cop")
            .unwrap()
            .unwrap()
            .saldo,
        500_000
    );
    assert!(ServicioMovimientos::listar(&ctx.movimientos)
        .unwrap()
        .is_empty());
}

#[test]
fn transferencia_con_saldo_insuficiente_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: "cta-efectivo".to_string(),
            destino_id: "cta-banco".to_string(),
            fecha: fecha(2026, 12, 10),
            monto: 50_000,
            descripcion: "Excede saldo".to_string(),
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: "cta-efectivo".to_string(),
            saldo_actual: 20_000,
            monto_requerido: 50_000,
        })
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-efectivo")
            .unwrap()
            .unwrap()
            .saldo,
        20_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, "cta-banco")
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
}

#[test]
fn transferencia_con_cuenta_inexistente_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: "cta-banco".to_string(),
            destino_id: "cta-fantasma".to_string(),
            fecha: fecha(2026, 12, 10),
            monto: 5_000,
            descripcion: "Destino inexistente".to_string(),
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::CuentaNoEncontrada(
            "cta-fantasma".to_string()
        ))
    );
}

// ============================================================
// CRUD Y VALIDACIONES DE CATEGORÍAS
// ============================================================

#[test]
fn crud_categoria_completo() {
    let mut ctx = ContextoPrueba::vacio();

    let salario = Categoria {
        id: "cat-salario".to_string(),
        nombre: "Salario".to_string(),
        tipo: DireccionFlujo::Entrada,
    };
    let creada = ServicioCategorias::crear(&mut ctx.categorias, salario.clone()).unwrap();
    assert_eq!(creada, salario);

    let renta = Categoria {
        id: "cat-renta".to_string(),
        nombre: "Renta".to_string(),
        tipo: DireccionFlujo::Salida,
    };
    ServicioCategorias::crear(&mut ctx.categorias, renta).unwrap();

    assert_eq!(
        ServicioCategorias::obtener(&ctx.categorias, "cat-salario").unwrap(),
        Some(salario)
    );
    assert_eq!(ServicioCategorias::listar(&ctx.categorias).unwrap().len(), 2);

    let actualizada = ServicioCategorias::actualizar(
        &mut ctx.categorias,
        "cat-renta",
        "Vivienda y Renta".to_string(),
        DireccionFlujo::Salida,
    )
    .unwrap();
    assert_eq!(actualizada.nombre, "Vivienda y Renta");

    let eliminada =
        ServicioCategorias::eliminar(&mut ctx.categorias, &ctx.movimientos, "cat-renta").unwrap();
    assert_eq!(eliminada.id, "cat-renta");
    assert!(ServicioCategorias::obtener(&ctx.categorias, "cat-renta")
        .unwrap()
        .is_none());
}

#[test]
fn crear_categoria_duplicada_falla() {
    let mut ctx = ContextoPrueba::vacio();
    let cat = Categoria {
        id: "cat-servicios".to_string(),
        nombre: "Servicios".to_string(),
        tipo: DireccionFlujo::Salida,
    };
    ServicioCategorias::crear(&mut ctx.categorias, cat.clone()).unwrap();

    let res = ServicioCategorias::crear(&mut ctx.categorias, cat);
    assert_eq!(
        res,
        Err(ErrorFinanzas::CategoriaYaExiste(
            "cat-servicios".to_string()
        ))
    );
}

#[test]
fn registrar_movimiento_con_categoria_valida_y_proteger_eliminacion() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioCategorias::crear(
        &mut ctx.categorias,
        Categoria {
            id: "cat-salario".to_string(),
            nombre: "Salario".to_string(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();

    let mov = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: Some("cat-salario".to_string()),
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 200_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Quincena".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    )
    .unwrap();

    assert_eq!(mov.categoria_id, Some("cat-salario".to_string()));

    let res_eliminar =
        ServicioCategorias::eliminar(&mut ctx.categorias, &ctx.movimientos, "cat-salario");
    assert_eq!(
        res_eliminar,
        Err(ErrorFinanzas::CategoriaEnUso("cat-salario".to_string()))
    );
}

#[test]
fn registrar_movimiento_con_categoria_inexistente_o_incompatible_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioCategorias::crear(
        &mut ctx.categorias,
        Categoria {
            id: "cat-salario".to_string(),
            nombre: "Salario".to_string(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();

    let res_inexistente = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: Some("cat-no-existe".to_string()),
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 5_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Sin categoría válida".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    );
    assert_eq!(
        res_inexistente,
        Err(ErrorFinanzas::CategoriaNoEncontrada(
            "cat-no-existe".to_string()
        ))
    );

    let res_incompatible = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: "cta-banco".to_string(),
            categoria_id: Some("cat-salario".to_string()),
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 5_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Gasto con categoría de ingreso".to_string(),
            estado: EstadoTransaccion::Completado,
        },
    );
    assert_eq!(
        res_incompatible,
        Err(ErrorFinanzas::CategoriaIncompatible {
            categoria_id: "cat-salario".to_string(),
            esperado: DireccionFlujo::Entrada,
            recibido: DireccionFlujo::Salida,
        })
    );
}
