use std::collections::HashMap;

use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, CuentaId, Dinero, DireccionFlujo,
    EstadoEjecucionPresupuesto, EstadoTransaccion, Moneda, Movimiento, MovimientoId, NaiveDate,
    NuevaCategoria, NuevaCuenta, NuevoMovimiento, NuevoPresupuesto, PeriodoMensual, Presupuesto,
    PresupuestoId, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::{
    RepositorioCategorias, RepositorioCuentas, RepositorioMonedas, RepositorioMovimientos,
    RepositorioPresupuestos,
};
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
    categorias: HashMap<CategoriaId, Categoria>,
    contador: i64,
}

impl RepositorioCategorias for FakeRepoCategorias {
    fn guardar(&mut self, nueva: NuevaCategoria) -> Result<Categoria, ErrorFinanzas> {
        self.contador += 1;
        let id = CategoriaId(self.contador);
        let categoria = Categoria {
            id,
            nombre: nueva.nombre,
            tipo: nueva.tipo,
        };
        self.categorias.insert(id, categoria.clone());
        Ok(categoria)
    }

    fn obtener(&self, id: CategoriaId) -> Result<Option<Categoria>, ErrorFinanzas> {
        Ok(self.categorias.get(&id).cloned())
    }

    fn listar(&self) -> Result<Vec<Categoria>, ErrorFinanzas> {
        Ok(self.categorias.values().cloned().collect())
    }

    fn actualizar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas> {
        if !self.categorias.contains_key(&categoria.id) {
            return Err(ErrorFinanzas::CategoriaNoEncontrada(categoria.id));
        }
        self.categorias.insert(categoria.id, categoria.clone());
        Ok(categoria)
    }

    fn eliminar(&mut self, id: CategoriaId) -> Result<Categoria, ErrorFinanzas> {
        self.categorias
            .remove(&id)
            .ok_or(ErrorFinanzas::CategoriaNoEncontrada(id))
    }

    fn existe(&self, id: CategoriaId) -> Result<bool, ErrorFinanzas> {
        Ok(self.categorias.contains_key(&id))
    }
}

#[derive(Default)]
struct FakeRepoCuentas {
    cuentas: HashMap<CuentaId, Cuenta>,
    contador: i64,
}

impl RepositorioCuentas for FakeRepoCuentas {
    fn guardar(&mut self, nueva: NuevaCuenta) -> Result<Cuenta, ErrorFinanzas> {
        self.contador += 1;
        let id = CuentaId(self.contador);
        let cuenta = Cuenta {
            id,
            nombre: nueva.nombre,
            tipo: nueva.tipo,
            moneda: nueva.moneda,
            saldo: nueva.saldo,
        };
        self.cuentas.insert(id, cuenta.clone());
        Ok(cuenta)
    }

    fn obtener(&self, id: CuentaId) -> Result<Option<Cuenta>, ErrorFinanzas> {
        Ok(self.cuentas.get(&id).cloned())
    }

    fn listar(&self) -> Result<Vec<Cuenta>, ErrorFinanzas> {
        Ok(self.cuentas.values().cloned().collect())
    }

    fn actualizar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas> {
        if !self.cuentas.contains_key(&cuenta.id) {
            return Err(ErrorFinanzas::CuentaNoEncontrada(cuenta.id));
        }
        self.cuentas.insert(cuenta.id, cuenta.clone());
        Ok(cuenta)
    }

    fn eliminar(&mut self, id: CuentaId) -> Result<Cuenta, ErrorFinanzas> {
        self.cuentas
            .remove(&id)
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(id))
    }

    fn existe(&self, id: CuentaId) -> Result<bool, ErrorFinanzas> {
        Ok(self.cuentas.contains_key(&id))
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
    contador: i64,
}

impl RepositorioMovimientos for FakeRepoMovimientos {
    fn guardar(&mut self, nuevo: NuevoMovimiento) -> Result<Movimiento, ErrorFinanzas> {
        self.contador += 1;
        let movimiento = Movimiento {
            id: MovimientoId(self.contador),
            fecha: nuevo.fecha,
            monto: nuevo.monto,
            cuenta_id: nuevo.cuenta_id,
            categoria_id: nuevo.categoria_id,
            transaccion: nuevo.transaccion,
            tipo: nuevo.tipo,
            descripcion: nuevo.descripcion,
            estado: nuevo.estado,
            movimiento_asociado_id: nuevo.movimiento_asociado_id,
            deuda_id: nuevo.deuda_id,
            cuotas_totales: nuevo.cuotas_totales,
        };
        self.movimientos.push(movimiento.clone());
        Ok(movimiento)
    }

    fn obtener(&self, id: MovimientoId) -> Result<Option<Movimiento>, ErrorFinanzas> {
        Ok(self.movimientos.iter().find(|m| m.id == id).cloned())
    }

    fn listar(&self) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        Ok(self.movimientos.clone())
    }

    fn listar_por_cuenta(&self, cuenta_id: CuentaId) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        Ok(self
            .movimientos
            .iter()
            .filter(|m| m.cuenta_id == cuenta_id)
            .cloned()
            .collect())
    }

    fn listar_por_deuda(&self, deuda_id: MovimientoId) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        Ok(self
            .movimientos
            .iter()
            .filter(|m| m.deuda_id == Some(deuda_id))
            .cloned()
            .collect())
    }

    fn actualizar(&mut self, movimiento: Movimiento) -> Result<Movimiento, ErrorFinanzas> {
        let Some(pos) = self.movimientos.iter().position(|m| m.id == movimiento.id) else {
            return Err(ErrorFinanzas::MovimientoNoEncontrado(movimiento.id));
        };
        self.movimientos[pos] = movimiento.clone();
        Ok(movimiento)
    }

    fn eliminar(&mut self, id: MovimientoId) -> Result<Movimiento, ErrorFinanzas> {
        let Some(pos) = self.movimientos.iter().position(|m| m.id == id) else {
            return Err(ErrorFinanzas::MovimientoNoEncontrado(id));
        };
        Ok(self.movimientos.remove(pos))
    }

    fn existe_con_categoria(&self, categoria_id: CategoriaId) -> Result<bool, ErrorFinanzas> {
        Ok(self
            .movimientos
            .iter()
            .any(|m| m.categoria_id == Some(categoria_id)))
    }

    fn tiene_pagos_vinculados(&self, deuda_id: MovimientoId) -> Result<bool, ErrorFinanzas> {
        Ok(self
            .movimientos
            .iter()
            .any(|m| m.deuda_id == Some(deuda_id)))
    }
}

#[derive(Default)]
struct FakeRepoPresupuestos {
    presupuestos: Vec<Presupuesto>,
    contador: i64,
}

impl RepositorioPresupuestos for FakeRepoPresupuestos {
    fn guardar(&mut self, nuevo: NuevoPresupuesto) -> Result<Presupuesto, ErrorFinanzas> {
        self.contador += 1;
        let presupuesto = Presupuesto {
            id: PresupuestoId(self.contador),
            periodo: nuevo.periodo,
            categoria_id: nuevo.categoria_id,
            monto: nuevo.monto,
        };
        self.presupuestos.push(presupuesto.clone());
        Ok(presupuesto)
    }

    fn obtener(&self, id: PresupuestoId) -> Result<Option<Presupuesto>, ErrorFinanzas> {
        Ok(self.presupuestos.iter().find(|p| p.id == id).cloned())
    }

    fn obtener_por_clave(
        &self,
        periodo: PeriodoMensual,
        categoria_id: CategoriaId,
        codigo_moneda: &str,
    ) -> Result<Option<Presupuesto>, ErrorFinanzas> {
        Ok(self
            .presupuestos
            .iter()
            .find(|p| {
                p.periodo == periodo
                    && p.categoria_id == categoria_id
                    && p.monto.moneda.codigo == codigo_moneda
            })
            .cloned())
    }

    fn listar(&self) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        Ok(self.presupuestos.clone())
    }

    fn listar_por_periodo(
        &self,
        periodo: PeriodoMensual,
    ) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        Ok(self
            .presupuestos
            .iter()
            .filter(|p| p.periodo == periodo)
            .cloned()
            .collect())
    }

    fn actualizar(&mut self, presupuesto: Presupuesto) -> Result<Presupuesto, ErrorFinanzas> {
        let Some(pos) = self
            .presupuestos
            .iter()
            .position(|p| p.id == presupuesto.id)
        else {
            return Err(ErrorFinanzas::PresupuestoNoEncontrado(presupuesto.id));
        };
        self.presupuestos[pos] = presupuesto.clone();
        Ok(presupuesto)
    }

    fn eliminar(&mut self, id: PresupuestoId) -> Result<Presupuesto, ErrorFinanzas> {
        let Some(pos) = self.presupuestos.iter().position(|p| p.id == id) else {
            return Err(ErrorFinanzas::PresupuestoNoEncontrado(id));
        };
        Ok(self.presupuestos.remove(pos))
    }

    fn existe_con_categoria(&self, categoria_id: CategoriaId) -> Result<bool, ErrorFinanzas> {
        Ok(self
            .presupuestos
            .iter()
            .any(|p| p.categoria_id == categoria_id))
    }

    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas> {
        Ok(self
            .presupuestos
            .iter()
            .any(|p| p.monto.moneda.codigo == codigo_moneda))
    }
}

struct ContextoPrueba {
    monedas: FakeRepoMonedas,
    categorias: FakeRepoCategorias,
    cuentas: FakeRepoCuentas,
    movimientos: FakeRepoMovimientos,
    presupuestos: FakeRepoPresupuestos,
    cta_banco: CuentaId,
    cta_efectivo: CuentaId,
}

impl ContextoPrueba {
    fn vacio() -> Self {
        Self {
            monedas: FakeRepoMonedas::default(),
            categorias: FakeRepoCategorias::default(),
            cuentas: FakeRepoCuentas::default(),
            movimientos: FakeRepoMovimientos::default(),
            presupuestos: FakeRepoPresupuestos::default(),
            cta_banco: CuentaId(0),
            cta_efectivo: CuentaId(0),
        }
    }

    fn con_cuentas_usd() -> Self {
        let mut ctx = Self::vacio();
        let usd = moneda_usd();
        ServicioMonedas::crear(&mut ctx.monedas, usd.clone()).unwrap();

        let banco = ServicioCuentas::crear(
            &mut ctx.cuentas,
            &ctx.monedas,
            NuevaCuenta {
                nombre: "Cuenta Nómina".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 100_000,
            },
        )
        .unwrap();

        let efectivo = ServicioCuentas::crear(
            &mut ctx.cuentas,
            &ctx.monedas,
            NuevaCuenta {
                nombre: "Billetera".to_string(),
                tipo: TipoCuenta::Efectivo,
                moneda: usd,
                saldo: 20_000,
            },
        )
        .unwrap();

        ctx.cta_banco = banco.id;
        ctx.cta_efectivo = efectivo.id;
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

    let creada = ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()).unwrap();
    assert_eq!(creada.codigo, "USD");
    assert_eq!(creada.decimales, 2);

    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();

    let obtenida = ServicioMonedas::obtener(&ctx.monedas, "USD")
        .unwrap()
        .unwrap();
    assert_eq!(obtenida, moneda_usd());
    assert_eq!(ServicioMonedas::listar(&ctx.monedas).unwrap().len(), 2);

    let actualizada =
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP", 2)
            .unwrap();
    assert_eq!(actualizada.decimales, 2);

    let eliminada =
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "COP")
            .unwrap();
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

    let res = ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "USD");
    assert_eq!(res, Err(ErrorFinanzas::MonedaEnUso("USD".to_string())));
}

#[test]
fn actualizar_decimales_moneda_en_uso_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let res =
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "USD", 0);
    assert_eq!(
        res,
        Err(ErrorFinanzas::DecimalesMonedaEnUso("USD".to_string()))
    );
    assert_eq!(
        ServicioMonedas::obtener(&ctx.monedas, "USD")
            .unwrap()
            .unwrap()
            .decimales,
        2
    );

    // Guardar sin cambiar los decimales sigue siendo válido
    let sin_cambio =
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "USD", 2)
            .unwrap();
    assert_eq!(sin_cambio.decimales, 2);
}

#[test]
fn actualizar_y_eliminar_moneda_inexistente_falla() {
    let mut ctx = ContextoPrueba::vacio();

    assert_eq!(
        ServicioMonedas::actualizar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "EUR", 2),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".to_string()))
    );
    assert_eq!(
        ServicioMonedas::eliminar(&mut ctx.monedas, &ctx.cuentas, &ctx.presupuestos, "EUR"),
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

    let creada = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
            nombre: "Ahorros".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd,
            saldo: 50_000,
        },
    )
    .unwrap();
    assert_eq!(creada.id, CuentaId(1));

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, creada.id).unwrap(),
        Some(creada.clone())
    );
    assert_eq!(ServicioCuentas::listar(&ctx.cuentas).unwrap().len(), 1);

    let actualizada = ServicioCuentas::actualizar(
        &mut ctx.cuentas,
        creada.id,
        "Fondo de Inversión".to_string(),
        TipoCuenta::Inversion,
    )
    .unwrap();
    assert_eq!(actualizada.nombre, "Fondo de Inversión");
    assert_eq!(actualizada.tipo, TipoCuenta::Inversion);
    assert_eq!(actualizada.saldo, 50_000);

    let eliminada = ServicioCuentas::eliminar(&mut ctx.cuentas, creada.id).unwrap();
    assert_eq!(eliminada.id, creada.id);
    assert!(ServicioCuentas::obtener(&ctx.cuentas, creada.id)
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
        NuevaCuenta {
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
fn actualizar_y_eliminar_cuenta_inexistente_falla() {
    let mut ctx = ContextoPrueba::vacio();
    let id_inexistente = CuentaId(999);

    assert_eq!(
        ServicioCuentas::actualizar(
            &mut ctx.cuentas,
            id_inexistente,
            "Nombre".to_string(),
            TipoCuenta::Efectivo,
        ),
        Err(ErrorFinanzas::CuentaNoEncontrada(id_inexistente))
    );
    assert_eq!(
        ServicioCuentas::eliminar(&mut ctx.cuentas, id_inexistente),
        Err(ErrorFinanzas::CuentaNoEncontrada(id_inexistente))
    );
}

// ============================================================
// SIMULAR REGISTROS DE MOVIMIENTOS
// ============================================================

#[test]
fn registrar_movimiento_entrada_y_salida_actualiza_saldo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let mov_ingreso = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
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
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(mov_ingreso.tipo, DireccionFlujo::Entrada);
    assert_eq!(mov_ingreso.cuenta_id, ctx.cta_banco);
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        150_000
    );

    let mov_gasto = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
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
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(mov_gasto.tipo, DireccionFlujo::Salida);
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        146_500
    );
    assert_eq!(
        ServicioMovimientos::listar_por_cuenta(&ctx.movimientos, ctx.cta_banco)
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
            cuenta_id: ctx.cta_banco,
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
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(mov.estado, EstadoTransaccion::Pendiente);
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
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
            cuenta_id: ctx.cta_banco,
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
            cuotas_totales: None,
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
            cuenta_id: ctx.cta_efectivo,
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
            cuotas_totales: None,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: ctx.cta_efectivo,
            saldo_actual: 20_000,
            monto_requerido: 99_999,
        })
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_efectivo)
            .unwrap()
            .unwrap()
            .saldo,
        20_000
    );
}

#[test]
fn tarjeta_credito_permite_saldo_negativo() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let tc = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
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
            cuenta_id: tc.id,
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
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, tc.id)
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
            cuenta_id: ctx.cta_banco,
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
            cuotas_totales: None,
        },
    );

    assert_eq!(res, Err(ErrorFinanzas::MontoInvalido(0)));
}

#[test]
fn registrar_movimiento_con_desbordamiento_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let cta_max = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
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
            cuenta_id: cta_max.id,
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
            cuotas_totales: None,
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
            origen_id: ctx.cta_banco,
            destino_id: ctx.cta_efectivo,
            fecha: fecha(2026, 12, 10),
            monto: 30_000,
            descripcion: "Retiro en cajero".to_string(),
            deuda_id: None,
        },
    )
    .unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        70_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_efectivo)
            .unwrap()
            .unwrap()
            .saldo,
        50_000
    );

    assert_eq!(salida.transaccion, ClasificacionTransaccion::Transferencia);
    assert_eq!(salida.tipo, DireccionFlujo::Salida);
    assert_eq!(salida.cuenta_id, ctx.cta_banco);
    assert_eq!(salida.monto.monto, 30_000);

    assert_eq!(entrada.transaccion, ClasificacionTransaccion::Transferencia);
    assert_eq!(entrada.tipo, DireccionFlujo::Entrada);
    assert_eq!(entrada.cuenta_id, ctx.cta_efectivo);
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
            origen_id: ctx.cta_banco,
            destino_id: ctx.cta_banco,
            fecha: fecha(2026, 12, 10),
            monto: 10_000,
            descripcion: "Auto-transferencia".to_string(),
            deuda_id: None,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::MismaCuentaTransferencia(ctx.cta_banco))
    );
}

#[test]
fn transferencia_con_monedas_diferentes_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let cop = moneda_cop();
    ServicioMonedas::crear(&mut ctx.monedas, cop.clone()).unwrap();
    let cta_cop = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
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
            origen_id: ctx.cta_banco,
            destino_id: cta_cop.id,
            fecha: fecha(2026, 12, 10),
            monto: 10_000,
            descripcion: "Intento entre monedas distintas".to_string(),
            deuda_id: None,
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
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, cta_cop.id)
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
            origen_id: ctx.cta_efectivo,
            destino_id: ctx.cta_banco,
            fecha: fecha(2026, 12, 10),
            monto: 50_000,
            descripcion: "Excede saldo".to_string(),
            deuda_id: None,
        },
    );

    assert_eq!(
        res,
        Err(ErrorFinanzas::SaldoInsuficiente {
            cuenta_id: ctx.cta_efectivo,
            saldo_actual: 20_000,
            monto_requerido: 50_000,
        })
    );
}

#[test]
fn transferencia_con_cuenta_inexistente_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let fantasma = CuentaId(999);

    let res = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: ctx.cta_banco,
            destino_id: fantasma,
            fecha: fecha(2026, 12, 10),
            monto: 5_000,
            descripcion: "Destino inexistente".to_string(),
            deuda_id: None,
        },
    );

    assert_eq!(res, Err(ErrorFinanzas::CuentaNoEncontrada(fantasma)));
}

// ============================================================
// CRUD Y VALIDACIONES DE CATEGORÍAS
// ============================================================

#[test]
fn crud_categoria_completo() {
    let mut ctx = ContextoPrueba::vacio();

    let salario = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Salario".to_string(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();
    assert_eq!(salario.id, CategoriaId(1));

    let renta = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Renta".to_string(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();

    assert_eq!(
        ServicioCategorias::obtener(&ctx.categorias, salario.id).unwrap(),
        Some(salario)
    );
    assert_eq!(ServicioCategorias::listar(&ctx.categorias).unwrap().len(), 2);

    let actualizada = ServicioCategorias::actualizar(
        &mut ctx.categorias,
        renta.id,
        "Vivienda y Renta".to_string(),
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
fn registrar_movimiento_con_categoria_valida_y_proteger_eliminacion() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let salario = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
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
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(salario.id),
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 200_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Quincena".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(mov.categoria_id, Some(salario.id));

    let res_eliminar = ServicioCategorias::eliminar(
        &mut ctx.categorias,
        &ctx.movimientos,
        &ctx.presupuestos,
        salario.id,
    );
    assert_eq!(res_eliminar, Err(ErrorFinanzas::CategoriaEnUso(salario.id)));
}

#[test]
fn registrar_movimiento_con_categoria_inexistente_o_incompatible_falla() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let salario = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Salario".to_string(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();
    let inexistente = CategoriaId(999);

    let res_inexistente = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(inexistente),
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 5_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Sin categoría válida".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    );
    assert_eq!(
        res_inexistente,
        Err(ErrorFinanzas::CategoriaNoEncontrada(inexistente))
    );

    let res_incompatible = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(salario.id),
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 5_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Gasto con categoría de ingreso".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    );
    assert_eq!(
        res_incompatible,
        Err(ErrorFinanzas::CategoriaIncompatible {
            categoria_id: salario.id,
            esperado: DireccionFlujo::Entrada,
            recibido: DireccionFlujo::Salida,
        })
    );
}

// ============================================================
// ACTUALIZAR Y ELIMINAR MOVIMIENTOS
// ============================================================

#[test]
fn actualizar_movimiento_recalcula_saldos_y_descripcion() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let mov = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 20_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Cena".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // Banco pasó de 100_000 a 80_000
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        80_000
    );

    // Editamos: cambia de cuenta a efectivo y monto a 5_000
    let actualizado = ServicioMovimientos::actualizar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        mov.id,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_efectivo,
            categoria_id: None,
            fecha: fecha(2026, 12, 11),
            monto: Dinero {
                monto: 5_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Cena corregida".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(actualizado.descripcion, "Cena corregida");
    assert_eq!(actualizado.cuenta_id, ctx.cta_efectivo);
    // Banco vuelve a 100_000 y Efectivo baja de 20_000 a 15_000
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_efectivo)
            .unwrap()
            .unwrap()
            .saldo,
        15_000
    );
}

#[test]
fn eliminar_movimiento_revierte_saldo_si_completado() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    let mov = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: None,
            fecha: fecha(2026, 12, 10),
            monto: Dinero {
                monto: 15_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Compra".to_string(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        85_000
    );

    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, mov.id).unwrap();

    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, mov.id)
        .unwrap()
        .is_none());
}

#[test]
fn eliminar_movimiento_de_transferencia_elimina_asociado_y_revierte_ambos_saldos() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();

    // Caso 1: eliminar desde el movimiento de salida
    let (salida, entrada) = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: ctx.cta_banco,
            destino_id: ctx.cta_efectivo,
            fecha: fecha(2026, 12, 11),
            monto: 25_000,
            descripcion: "Retiro ATM".to_string(),
            deuda_id: None,
        },
    )
    .unwrap();

    assert_eq!(salida.movimiento_asociado_id, Some(entrada.id));
    assert_eq!(entrada.movimiento_asociado_id, Some(salida.id));
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        75_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_efectivo)
            .unwrap()
            .unwrap()
            .saldo,
        45_000
    );

    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, salida.id).unwrap();

    assert!(ServicioMovimientos::obtener(&ctx.movimientos, salida.id)
        .unwrap()
        .is_none());
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, entrada.id)
        .unwrap()
        .is_none());
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_efectivo)
            .unwrap()
            .unwrap()
            .saldo,
        20_000
    );

    // Caso 2: eliminar desde el movimiento de entrada
    let (salida2, entrada2) = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: ctx.cta_banco,
            destino_id: ctx.cta_efectivo,
            fecha: fecha(2026, 12, 12),
            monto: 10_000,
            descripcion: "Otro retiro".to_string(),
            deuda_id: None,
        },
    )
    .unwrap();

    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, entrada2.id).unwrap();

    assert!(ServicioMovimientos::obtener(&ctx.movimientos, salida2.id)
        .unwrap()
        .is_none());
    assert!(ServicioMovimientos::obtener(&ctx.movimientos, entrada2.id)
        .unwrap()
        .is_none());
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        100_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_efectivo)
            .unwrap()
            .unwrap()
            .saldo,
        20_000
    );
}

// ============================================================
// PRESUPUESTOS MENSUALES
// ============================================================

fn dinero(monto: i64, moneda: &Moneda) -> Dinero {
    Dinero {
        monto,
        moneda: moneda.clone(),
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
    assert_eq!(
        diciembre.mes_siguiente(),
        PeriodoMensual::nuevo(2027, 1).unwrap()
    );
    assert_eq!(
        PeriodoMensual::desde_fecha(fecha(2026, 12, 15)),
        diciembre
    );
    assert!(diciembre.contiene_fecha(fecha(2026, 12, 1)));
    assert!(!diciembre.contiene_fecha(fecha(2026, 11, 30)));
}

#[test]
fn presupuestos_crud_definir_y_validaciones() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioMonedas::crear(
        &mut ctx.monedas,
        Moneda {
            codigo: "COP".into(),
            decimales: 0,
        },
    )
    .unwrap();

    let comida = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Alimentación".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let salario = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Salario".into(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();

    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    // Validaciones de entrada
    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            SolicitudPresupuesto {
                periodo: dic,
                categoria_id: comida.id,
                codigo_moneda: "USD".into(),
                monto: 0,
            },
        ),
        Err(ErrorFinanzas::MontoInvalido(0))
    );
    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            SolicitudPresupuesto {
                periodo: dic,
                categoria_id: CategoriaId(999),
                codigo_moneda: "USD".into(),
                monto: 10_000,
            },
        ),
        Err(ErrorFinanzas::CategoriaNoEncontrada(CategoriaId(999)))
    );
    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            SolicitudPresupuesto {
                periodo: dic,
                categoria_id: comida.id,
                codigo_moneda: "EUR".into(),
                monto: 10_000,
            },
        ),
        Err(ErrorFinanzas::MonedaNoEncontrada("EUR".into()))
    );

    // Crear gasto e ingreso presupuestados
    let p_comida = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: comida.id,
            codigo_moneda: "USD".into(),
            monto: 50_000,
        },
    )
    .unwrap();
    assert_eq!(p_comida.monto.moneda.decimales, 2);

    // Duplicado rechazado por `crear`
    assert_eq!(
        ServicioPresupuestos::crear(
            &ctx.categorias,
            &ctx.monedas,
            &mut ctx.presupuestos,
            SolicitudPresupuesto {
                periodo: dic,
                categoria_id: comida.id,
                codigo_moneda: "USD".into(),
                monto: 60_000,
            },
        ),
        Err(ErrorFinanzas::PresupuestoDuplicado {
            periodo: dic,
            categoria_id: comida.id,
            moneda_codigo: "USD".into(),
        })
    );

    // `definir` actualiza si ya existe y crea si no existe
    let p_comida_actualizado = ServicioPresupuestos::definir(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: comida.id,
            codigo_moneda: "USD".into(),
            monto: 55_000,
        },
    )
    .unwrap();
    assert_eq!(p_comida_actualizado.id, p_comida.id);
    assert_eq!(p_comida_actualizado.monto.monto, 55_000);

    let p_salario = ServicioPresupuestos::definir(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: salario.id,
            codigo_moneda: "USD".into(),
            monto: 300_000,
        },
    )
    .unwrap();

    // Misma categoría en otra moneda sí es válida
    let p_comida_cop = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: comida.id,
            codigo_moneda: "COP".into(),
            monto: 1_200_000,
        },
    )
    .unwrap();
    assert_eq!(p_comida_cop.monto.moneda.decimales, 0);

    assert_eq!(
        ServicioPresupuestos::listar_por_periodo(&ctx.presupuestos, dic)
            .unwrap()
            .len(),
        3
    );
    assert!(ctx.presupuestos.existe_con_categoria(comida.id).unwrap());
    assert!(ctx.presupuestos.existe_con_moneda("COP").unwrap());

    // Actualizar por id y eliminar
    let p_editado =
        ServicioPresupuestos::actualizar(&mut ctx.presupuestos, p_salario.id, 320_000).unwrap();
    assert_eq!(p_editado.monto.monto, 320_000);
    assert_eq!(
        ServicioPresupuestos::actualizar(&mut ctx.presupuestos, p_salario.id, -5),
        Err(ErrorFinanzas::MontoInvalido(-5))
    );
    assert_eq!(
        ServicioPresupuestos::actualizar(&mut ctx.presupuestos, PresupuestoId(999), 100),
        Err(ErrorFinanzas::PresupuestoNoEncontrado(PresupuestoId(999)))
    );

    ServicioPresupuestos::eliminar(&mut ctx.presupuestos, p_comida_cop.id).unwrap();
    assert!(!ctx.presupuestos.existe_con_moneda("COP").unwrap());
    assert_eq!(
        ServicioPresupuestos::eliminar(&mut ctx.presupuestos, p_comida_cop.id),
        Err(ErrorFinanzas::PresupuestoNoEncontrado(p_comida_cop.id))
    );
}

#[test]
fn copiar_mes_conserva_ajustes_del_destino_y_permite_editar() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    ServicioMonedas::crear(
        &mut ctx.monedas,
        Moneda {
            codigo: "COP".into(),
            decimales: 0,
        },
    )
    .unwrap();

    let comida = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Alimentación".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let transporte = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Transporte".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let salario = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Salario".into(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();

    let nov = PeriodoMensual::nuevo(2026, 11).unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    // Presupuestos en noviembre (USD + uno en COP que no debe copiarse al copiar USD)
    let p_nov_comida = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: nov,
            categoria_id: comida.id,
            codigo_moneda: "USD".into(),
            monto: 50_000,
        },
    )
    .unwrap();
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: nov,
            categoria_id: transporte.id,
            codigo_moneda: "USD".into(),
            monto: 20_000,
        },
    )
    .unwrap();
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: nov,
            categoria_id: salario.id,
            codigo_moneda: "USD".into(),
            monto: 300_000,
        },
    )
    .unwrap();
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: nov,
            categoria_id: comida.id,
            codigo_moneda: "COP".into(),
            monto: 800_000,
        },
    )
    .unwrap();

    // El usuario ya ajustó Alimentación en diciembre antes de copiar
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: comida.id,
            codigo_moneda: "USD".into(),
            monto: 65_000,
        },
    )
    .unwrap();

    // No permite copiar sobre el mismo período
    assert_eq!(
        ServicioPresupuestos::copiar_mes(&mut ctx.presupuestos, &ctx.monedas, dic, dic, "USD"),
        Err(ErrorFinanzas::MismoPeriodoCopia(dic))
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

    // Alimentación conservó su ajuste manual; Transporte y Salario se copiaron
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

    // No se copió la partida COP
    assert!(ctx
        .presupuestos
        .obtener_por_clave(dic, comida.id, "COP")
        .unwrap()
        .is_none());

    // Ajustar diciembre no altera noviembre
    ServicioPresupuestos::actualizar(&mut ctx.presupuestos, dic_transporte.id, 25_000).unwrap();
    assert_eq!(
        ServicioPresupuestos::obtener(&ctx.presupuestos, p_nov_comida.id)
            .unwrap()
            .unwrap()
            .monto
            .monto,
        50_000
    );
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
fn calcular_resumen_mensual_cruza_ingresos_y_gastos_solo_completados() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let usd = moneda_usd();
    let cop = Moneda {
        codigo: "COP".into(),
        decimales: 0,
    };
    ServicioMonedas::crear(&mut ctx.monedas, cop.clone()).unwrap();
    let cta_cop = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
            nombre: "Banco COP".into(),
            tipo: TipoCuenta::Banco,
            moneda: cop.clone(),
            saldo: 5_000_000,
        },
    )
    .unwrap();

    let salario = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Salario".into(),
            tipo: DireccionFlujo::Entrada,
        },
    )
    .unwrap();
    let comida = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Alimentación".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let transporte = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Transporte".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let ocio = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Ocio".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let sin_actividad = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Salud".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();

    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    // Presupuestos de diciembre en USD:
    // Ingresos: Salario 300.000
    // Gastos: Alimentación 50.000, Transporte 20.000 (Ocio sin presupuesto; Salud sin actividad)
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: salario.id,
            codigo_moneda: "USD".into(),
            monto: 300_000,
        },
    )
    .unwrap();
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: comida.id,
            codigo_moneda: "USD".into(),
            monto: 50_000,
        },
    )
    .unwrap();
    ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: transporte.id,
            codigo_moneda: "USD".into(),
            monto: 20_000,
        },
    )
    .unwrap();

    // 1) Ingreso completado en diciembre: 320.000 (supera meta en +20.000)
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(salario.id),
            fecha: fecha(2026, 12, 1),
            monto: dinero(320_000, &usd),
            transaccion: ClasificacionTransaccion::Ingreso,
            tipo: DireccionFlujo::Entrada,
            descripcion: "Nómina".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // 2) Gasto completado Alimentación: 60.000 (excedido en -10.000)
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(comida.id),
            fecha: fecha(2026, 12, 5),
            monto: dinero(60_000, &usd),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Supermercado".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // 3) Gasto completado Transporte: 18.000 (90% -> Atención, disponible +2.000)
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_efectivo,
            categoria_id: Some(transporte.id),
            fecha: fecha(2026, 12, 7),
            monto: dinero(18_000, &usd),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Transporte".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // 4) Gasto completado en categoría SIN presupuesto (Ocio: 5.000)
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(ocio.id),
            fecha: fecha(2026, 12, 8),
            monto: dinero(5_000, &usd),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Cine".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // 5) Gasto completado SIN categoría: 3.000
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: None,
            fecha: fecha(2026, 12, 9),
            monto: dinero(3_000, &usd),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Varios".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // 6) Movimiento PENDIENTE en diciembre: NO debe sumarse a real, sí contarse como excluido
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(comida.id),
            fecha: fecha(2026, 12, 10),
            monto: dinero(15_000, &usd),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Pedido pendiente".into(),
            estado: EstadoTransaccion::Pendiente,
            cuotas_totales: None,
        },
    )
    .unwrap();

    // 7) Transferencia entre cuentas en diciembre: NO debe contar como ingreso ni gasto
    ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: ctx.cta_banco,
            destino_id: ctx.cta_efectivo,
            fecha: fecha(2026, 12, 11),
            monto: 25_000,
            descripcion: "Retiro".into(),
            deuda_id: None,
        },
    )
    .unwrap();

    // 8) Movimiento en otro mes (noviembre) y en otra moneda (COP): ignorados
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_banco,
            categoria_id: Some(comida.id),
            fecha: fecha(2026, 11, 20),
            monto: dinero(99_000, &usd),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Noviembre".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();
    ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: cta_cop.id,
            categoria_id: Some(comida.id),
            fecha: fecha(2026, 12, 12),
            monto: dinero(200_000, &cop),
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "En COP".into(),
            estado: EstadoTransaccion::Completado,
            cuotas_totales: None,
        },
    )
    .unwrap();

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

    // Totales de ingresos
    assert_eq!(resumen.ingresos.presupuestado, 300_000);
    assert_eq!(resumen.ingresos.real, 320_000);
    assert_eq!(resumen.ingresos.sin_categoria, 0);
    assert_eq!(resumen.ingresos.diferencia(&DireccionFlujo::Entrada), 20_000);
    assert_eq!(
        resumen.ingresos.estado(&DireccionFlujo::Entrada),
        EstadoEjecucionPresupuesto::EnRango
    );

    // Totales de gastos (60.000 + 18.000 + 5.000 Ocio + 3.000 sin categoría = 86.000)
    assert_eq!(resumen.gastos.presupuestado, 70_000);
    assert_eq!(resumen.gastos.real, 86_000);
    assert_eq!(resumen.gastos.sin_categoria, 3_000);
    assert_eq!(resumen.gastos.diferencia(&DireccionFlujo::Salida), -16_000);
    assert_eq!(
        resumen.gastos.estado(&DireccionFlujo::Salida),
        EstadoEjecucionPresupuesto::Excedido
    );

    // Balance: presupuestado = 300k - 70k = 230k; real = 320k - 86k = 234k (+4k favorable)
    assert_eq!(resumen.balance_presupuestado(), 230_000);
    assert_eq!(resumen.balance_real(), 234_000);
    assert_eq!(resumen.diferencia_balance(), Ok(4_000));
    assert_eq!(resumen.movimientos_pendientes_excluidos, 1);
    assert!(resumen.tiene_presupuestos());

    // Salud (sin presupuesto ni movimientos) no debe aparecer
    assert!(!resumen
        .partidas
        .iter()
        .any(|p| p.categoria.id == sin_actividad.id));

    // Orden: presupuestadas primero alfabéticamente, luego sin presupuesto (Ocio)
    let nombres: Vec<&str> = resumen
        .partidas
        .iter()
        .map(|p| p.categoria.nombre.as_str())
        .collect();
    assert_eq!(nombres, vec!["Alimentación", "Salario", "Transporte", "Ocio"]);

    // Verificar estados individuales
    let p_comida = resumen
        .partidas
        .iter()
        .find(|p| p.categoria.id == comida.id)
        .unwrap();
    assert!(p_comida.excedido());
    assert_eq!(p_comida.diferencia(), -10_000);
    assert_eq!(p_comida.estado(), EstadoEjecucionPresupuesto::Excedido);

    let p_transporte = resumen
        .partidas
        .iter()
        .find(|p| p.categoria.id == transporte.id)
        .unwrap();
    assert!(!p_transporte.excedido());
    assert_eq!(p_transporte.diferencia(), 2_000);
    assert_eq!(p_transporte.estado(), EstadoEjecucionPresupuesto::Atencion);

    let p_ocio = resumen
        .partidas
        .iter()
        .find(|p| p.categoria.id == ocio.id)
        .unwrap();
    assert!(!p_ocio.tiene_presupuesto());
    assert_eq!(p_ocio.presupuestado, 0);
    assert_eq!(p_ocio.real, 5_000);
    assert_eq!(p_ocio.porcentaje_ejecucion(), None);
    assert_eq!(p_ocio.estado(), EstadoEjecucionPresupuesto::SinPresupuesto);
}

#[test]
fn presupuestos_protegen_eliminacion_de_categoria_y_moneda() {
    let mut ctx = ContextoPrueba::vacio();
    ServicioMonedas::crear(&mut ctx.monedas, moneda_cop()).unwrap();
    let comida = ServicioCategorias::crear(
        &mut ctx.categorias,
        NuevaCategoria {
            nombre: "Alimentación".into(),
            tipo: DireccionFlujo::Salida,
        },
    )
    .unwrap();
    let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

    let presupuesto = ServicioPresupuestos::crear(
        &ctx.categorias,
        &ctx.monedas,
        &mut ctx.presupuestos,
        SolicitudPresupuesto {
            periodo: dic,
            categoria_id: comida.id,
            codigo_moneda: "COP".into(),
            monto: 900_000,
        },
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
fn deuda_tarjeta_credito_con_cuotas_pagos_adelanto_y_reapertura() {
    use gfp_dominio::entidades::ProgresoDeuda;

    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
            nombre: "Visa".into(),
            tipo: TipoCuenta::TarjetaCredito,
            moneda: moneda_usd(),
            saldo: 0,
        },
    )
    .unwrap();

    // 1. Deuda pendiente en TarjetaCredito (Modelo B): descuenta saldo inmediatamente
    let deuda = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: visa.id,
            categoria_id: None,
            fecha: fecha(2026, 1, 15),
            monto: Dinero {
                monto: 60_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Laptop".into(),
            estado: EstadoTransaccion::Pendiente,
            cuotas_totales: Some(3),
        },
    )
    .unwrap();

    assert_eq!(deuda.estado, EstadoTransaccion::Pendiente);
    assert_eq!(deuda.cuotas_totales, Some(3));
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, visa.id)
            .unwrap()
            .unwrap()
            .saldo,
        -60_000
    );

    // 2. Cuota 1 (20_000) vinculada desde Banco hacia Visa
    let (sal1, ent1) = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: ctx.cta_banco,
            destino_id: visa.id,
            fecha: fecha(2026, 2, 10),
            monto: 20_000,
            descripcion: "Cuota 1/3".into(),
            deuda_id: Some(deuda.id),
        },
    )
    .unwrap();

    assert_eq!(sal1.deuda_id, None);
    assert_eq!(ent1.deuda_id, Some(deuda.id));
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        80_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, visa.id)
            .unwrap()
            .unwrap()
            .saldo,
        -40_000
    );

    let deuda_post_1 = ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda_post_1.estado, EstadoTransaccion::Pendiente);

    let pagos_1 = ServicioMovimientos::listar_por_deuda(&ctx.movimientos, deuda.id).unwrap();
    let refs_1: Vec<&Movimiento> = pagos_1.iter().collect();
    let prog_1 = ProgresoDeuda::calcular(&deuda_post_1, &refs_1);
    assert_eq!(prog_1.monto_pagado, 20_000);
    assert_eq!(prog_1.saldo_pendiente, 40_000);
    assert_eq!(prog_1.excedente, 0);
    assert_eq!(prog_1.cuotas_pagadas, 1);
    assert_eq!(prog_1.monto_cuota_sugerido(), 20_000);
    assert!(!prog_1.saldada());

    // 3. No se puede eliminar ni cambiar de cuenta una deuda con pagos vinculados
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
            SolicitudMovimiento {
                cuenta_id: ctx.cta_banco,
                categoria_id: None,
                fecha: fecha(2026, 1, 15),
                monto: Dinero {
                    monto: 60_000,
                    moneda: moneda_usd(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Laptop".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: None,
            },
        ),
        Err(ErrorFinanzas::DeudaConPagosVinculados(deuda.id))
    );

    // 4. Adelanto de saldo (50_000, supera el restante de 40_000): permitido y liquida deuda
    let (sal2, _ent2) = ServicioTransferencias::transferir(
        &mut ctx.cuentas,
        &mut ctx.movimientos,
        SolicitudTransferencia {
            origen_id: ctx.cta_banco,
            destino_id: visa.id,
            fecha: fecha(2026, 3, 5),
            monto: 50_000,
            descripcion: "Adelanto total".into(),
            deuda_id: Some(deuda.id),
        },
    )
    .unwrap();

    // Banco: 80_000 - 50_000 = 30_000; Visa: -40_000 + 50_000 = +10_000 (saldo a favor)
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        30_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, visa.id)
            .unwrap()
            .unwrap()
            .saldo,
        10_000
    );
    let deuda_saldada = ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda_saldada.estado, EstadoTransaccion::Completado);

    let pagos_2 = ServicioMovimientos::listar_por_deuda(&ctx.movimientos, deuda.id).unwrap();
    let refs_2: Vec<&Movimiento> = pagos_2.iter().collect();
    let prog_2 = ProgresoDeuda::calcular(&deuda_saldada, &refs_2);
    assert_eq!(prog_2.monto_pagado, 70_000);
    assert_eq!(prog_2.saldo_pendiente, 0);
    assert_eq!(prog_2.excedente, 10_000);
    assert_eq!(prog_2.cuotas_pagadas, 2);
    assert!(prog_2.saldada());

    // 5. Eliminar el segundo pago (desde el lado de salida en Banco) revierte saldos y reabre la deuda
    ServicioMovimientos::eliminar(&mut ctx.cuentas, &mut ctx.movimientos, sal2.id).unwrap();
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, ctx.cta_banco)
            .unwrap()
            .unwrap()
            .saldo,
        80_000
    );
    assert_eq!(
        ServicioCuentas::obtener(&ctx.cuentas, visa.id)
            .unwrap()
            .unwrap()
            .saldo,
        -40_000
    );
    let deuda_reabierta = ServicioMovimientos::obtener(&ctx.movimientos, deuda.id)
        .unwrap()
        .unwrap();
    assert_eq!(deuda_reabierta.estado, EstadoTransaccion::Pendiente);
}

#[test]
fn validaciones_cuotas_y_vinculacion_solo_tarjetas() {
    let mut ctx = ContextoPrueba::con_cuentas_usd();
    let visa = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
            nombre: "Visa".into(),
            tipo: TipoCuenta::TarjetaCredito,
            moneda: moneda_usd(),
            saldo: 0,
        },
    )
    .unwrap();
    let master = ServicioCuentas::crear(
        &mut ctx.cuentas,
        &ctx.monedas,
        NuevaCuenta {
            nombre: "Master".into(),
            tipo: TipoCuenta::TarjetaCredito,
            moneda: moneda_usd(),
            saldo: 0,
        },
    )
    .unwrap();

    // Cuotas = 0 falla
    assert_eq!(
        ServicioMovimientos::registrar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            SolicitudMovimiento {
                cuenta_id: visa.id,
                categoria_id: None,
                fecha: fecha(2026, 1, 10),
                monto: Dinero {
                    monto: 10_000,
                    moneda: moneda_usd(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Inválido".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: Some(0),
            },
        ),
        Err(ErrorFinanzas::CuotasInvalidas(0))
    );

    // Cuotas en Banco falla (solo tarjetas de crédito)
    assert_eq!(
        ServicioMovimientos::registrar(
            &mut ctx.cuentas,
            &ctx.categorias,
            &mut ctx.movimientos,
            SolicitudMovimiento {
                cuenta_id: ctx.cta_banco,
                categoria_id: None,
                fecha: fecha(2026, 1, 10),
                monto: Dinero {
                    monto: 10_000,
                    moneda: moneda_usd(),
                },
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "En banco".into(),
                estado: EstadoTransaccion::Pendiente,
                cuotas_totales: Some(3),
            },
        ),
        Err(ErrorFinanzas::CuotasSoloEnTarjetaCredito)
    );

    // Gasto pendiente en Efectivo no puede vincularse desde transferencia (solo tarjetas)
    let gasto_efectivo = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: ctx.cta_efectivo,
            categoria_id: None,
            fecha: fecha(2026, 1, 10),
            monto: Dinero {
                monto: 5_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Pendiente efectivo".into(),
            estado: EstadoTransaccion::Pendiente,
            cuotas_totales: None,
        },
    )
    .unwrap();
    assert_eq!(
        ServicioTransferencias::transferir(
            &mut ctx.cuentas,
            &mut ctx.movimientos,
            SolicitudTransferencia {
                origen_id: ctx.cta_banco,
                destino_id: ctx.cta_efectivo,
                fecha: fecha(2026, 1, 11),
                monto: 5_000,
                descripcion: "Intento inválido".into(),
                deuda_id: Some(gasto_efectivo.id),
            },
        ),
        Err(ErrorFinanzas::DeudaNoElegible(gasto_efectivo.id))
    );

    // Deuda de Visa no puede pagarse transfiriendo a Master
    let deuda_visa = ServicioMovimientos::registrar(
        &mut ctx.cuentas,
        &ctx.categorias,
        &mut ctx.movimientos,
        SolicitudMovimiento {
            cuenta_id: visa.id,
            categoria_id: None,
            fecha: fecha(2026, 1, 12),
            monto: Dinero {
                monto: 12_000,
                moneda: moneda_usd(),
            },
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Deuda Visa".into(),
            estado: EstadoTransaccion::Pendiente,
            cuotas_totales: Some(2),
        },
    )
    .unwrap();
    assert_eq!(
        ServicioTransferencias::transferir(
            &mut ctx.cuentas,
            &mut ctx.movimientos,
            SolicitudTransferencia {
                origen_id: ctx.cta_banco,
                destino_id: master.id,
                fecha: fecha(2026, 1, 15),
                monto: 6_000,
                descripcion: "Tarjeta equivocada".into(),
                deuda_id: Some(deuda_visa.id),
            },
        ),
        Err(ErrorFinanzas::DeudaCuentaIncompatible {
            deuda_id: deuda_visa.id,
            esperada: visa.id,
            recibida: master.id,
        })
    );
}
