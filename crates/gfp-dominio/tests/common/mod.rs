#![allow(dead_code)]

use std::collections::HashMap;

use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, CuentaId, Dinero, DireccionFlujo,
    EstadoTransaccion, Moneda, Movimiento, MovimientoId, NaiveDate, NuevaCategoria, NuevaCuenta,
    NuevoMovimiento, NuevoPresupuesto, PeriodoMensual, Presupuesto, PresupuestoId, TipoCuenta,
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
use gfp_dominio::servicios::transferencia_servicio::{
    ServicioTransferencias, SolicitudTransferencia,
};

// ============================================================
// FAKES EN MEMORIA (SOLO PARA TESTS DE INTEGRACIÓN DE DOMINIO)
// ============================================================

#[derive(Default)]
pub struct FakeRepoMonedas {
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
pub struct FakeRepoCategorias {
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
pub struct FakeRepoCuentas {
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
pub struct FakeRepoMovimientos {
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
pub struct FakeRepoPresupuestos {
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

// ============================================================
// CONTEXTO Y BUILDERS DE PRUEBA
// ============================================================

pub struct ContextoPrueba {
    pub monedas: FakeRepoMonedas,
    pub categorias: FakeRepoCategorias,
    pub cuentas: FakeRepoCuentas,
    pub movimientos: FakeRepoMovimientos,
    pub presupuestos: FakeRepoPresupuestos,
    pub cta_banco: CuentaId,
    pub cta_efectivo: CuentaId,
}

impl ContextoPrueba {
    pub fn vacio() -> Self {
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

    pub fn con_cuentas_usd() -> Self {
        let mut ctx = Self::vacio();
        ServicioMonedas::crear(&mut ctx.monedas, moneda_usd()).unwrap();
        ctx.cta_banco = ctx
            .crear_cuenta("Cuenta Nómina", TipoCuenta::Banco, moneda_usd(), 100_000)
            .id;
        ctx.cta_efectivo = ctx
            .crear_cuenta("Billetera", TipoCuenta::Efectivo, moneda_usd(), 20_000)
            .id;
        ctx
    }

    pub fn crear_cuenta(
        &mut self,
        nombre: &str,
        tipo: TipoCuenta,
        moneda: Moneda,
        saldo: i64,
    ) -> Cuenta {
        ServicioCuentas::crear(
            &mut self.cuentas,
            &self.monedas,
            NuevaCuenta {
                nombre: nombre.to_string(),
                tipo,
                moneda,
                saldo,
            },
        )
        .unwrap()
    }

    pub fn crear_tarjeta_usd(&mut self, nombre: &str, saldo: i64) -> Cuenta {
        self.crear_cuenta(nombre, TipoCuenta::TarjetaCredito, moneda_usd(), saldo)
    }

    pub fn crear_categoria(&mut self, nombre: &str, tipo: DireccionFlujo) -> Categoria {
        ServicioCategorias::crear(
            &mut self.categorias,
            NuevaCategoria {
                nombre: nombre.to_string(),
                tipo,
            },
        )
        .unwrap()
    }

    pub fn saldo(&self, cuenta_id: CuentaId) -> i64 {
        ServicioCuentas::obtener(&self.cuentas, cuenta_id)
            .unwrap()
            .expect("la cuenta debe existir")
            .saldo
    }

    pub fn registrar(&mut self, solicitud: SolicitudMovimiento) -> Result<Movimiento, ErrorFinanzas> {
        ServicioMovimientos::registrar(
            &mut self.cuentas,
            &self.categorias,
            &mut self.movimientos,
            solicitud,
        )
    }

    pub fn transferir(
        &mut self,
        solicitud: SolicitudTransferencia,
    ) -> Result<(Movimiento, Movimiento), ErrorFinanzas> {
        ServicioTransferencias::transferir(&mut self.cuentas, &mut self.movimientos, solicitud)
    }
}

pub fn moneda_usd() -> Moneda {
    Moneda {
        codigo: "USD".to_string(),
        decimales: 2,
    }
}

pub fn moneda_cop() -> Moneda {
    Moneda {
        codigo: "COP".to_string(),
        decimales: 0,
    }
}

pub fn dinero(monto: i64, moneda: Moneda) -> Dinero {
    Dinero { monto, moneda }
}

pub fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).expect("fecha válida de prueba")
}

pub fn solicitud_gasto(cuenta_id: CuentaId, fecha: NaiveDate, monto: i64) -> SolicitudMovimiento {
    SolicitudMovimiento {
        cuenta_id,
        categoria_id: None,
        fecha,
        monto: dinero(monto, moneda_usd()),
        transaccion: ClasificacionTransaccion::Gasto,
        tipo: DireccionFlujo::Salida,
        descripcion: "Gasto".to_string(),
        estado: EstadoTransaccion::Completado,
        cuotas_totales: None,
    }
}

pub fn solicitud_ingreso(cuenta_id: CuentaId, fecha: NaiveDate, monto: i64) -> SolicitudMovimiento {
    SolicitudMovimiento {
        cuenta_id,
        categoria_id: None,
        fecha,
        monto: dinero(monto, moneda_usd()),
        transaccion: ClasificacionTransaccion::Ingreso,
        tipo: DireccionFlujo::Entrada,
        descripcion: "Ingreso".to_string(),
        estado: EstadoTransaccion::Completado,
        cuotas_totales: None,
    }
}

pub fn transferencia(
    origen_id: CuentaId,
    destino_id: CuentaId,
    fecha: NaiveDate,
    monto: i64,
) -> SolicitudTransferencia {
    SolicitudTransferencia {
        origen_id,
        destino_id,
        fecha,
        monto,
        descripcion: String::new(),
        deuda_id: None,
    }
}
