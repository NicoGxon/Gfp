use crate::entidades::{
    Categoria, CategoriaId, Cuenta, CuentaId, Moneda, Movimiento, MovimientoId, NuevaCategoria,
    NuevaCuenta, NuevoMovimiento, NuevoPresupuesto, PeriodoMensual, Presupuesto, PresupuestoId,
};
use crate::errores::ErrorFinanzas;

pub trait RepositorioMonedas {
    fn guardar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas>;
    fn obtener(&self, codigo: &str) -> Result<Option<Moneda>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Moneda>, ErrorFinanzas>;
    fn actualizar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas>;
    fn eliminar(&mut self, codigo: &str) -> Result<Moneda, ErrorFinanzas>;
    fn existe(&self, codigo: &str) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioCategorias {
    fn guardar(&mut self, nueva: NuevaCategoria) -> Result<Categoria, ErrorFinanzas>;
    fn obtener(&self, id: CategoriaId) -> Result<Option<Categoria>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Categoria>, ErrorFinanzas>;
    fn actualizar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas>;
    fn eliminar(&mut self, id: CategoriaId) -> Result<Categoria, ErrorFinanzas>;
    fn existe(&self, id: CategoriaId) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioCuentas {
    fn guardar(&mut self, nueva: NuevaCuenta) -> Result<Cuenta, ErrorFinanzas>;
    fn obtener(&self, id: CuentaId) -> Result<Option<Cuenta>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Cuenta>, ErrorFinanzas>;
    fn actualizar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas>;
    fn eliminar(&mut self, id: CuentaId) -> Result<Cuenta, ErrorFinanzas>;
    fn existe(&self, id: CuentaId) -> Result<bool, ErrorFinanzas>;
    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioMovimientos {
    fn guardar(&mut self, nuevo: NuevoMovimiento) -> Result<Movimiento, ErrorFinanzas>;
    fn obtener(&self, id: MovimientoId) -> Result<Option<Movimiento>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Movimiento>, ErrorFinanzas>;
    fn listar_por_cuenta(&self, cuenta_id: CuentaId) -> Result<Vec<Movimiento>, ErrorFinanzas>;
    fn listar_por_deuda(&self, deuda_id: MovimientoId) -> Result<Vec<Movimiento>, ErrorFinanzas>;
    fn actualizar(&mut self, movimiento: Movimiento) -> Result<Movimiento, ErrorFinanzas>;
    fn eliminar(&mut self, id: MovimientoId) -> Result<Movimiento, ErrorFinanzas>;
    fn existe_con_categoria(&self, categoria_id: CategoriaId) -> Result<bool, ErrorFinanzas>;
    fn tiene_pagos_vinculados(&self, deuda_id: MovimientoId) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioPresupuestos {
    fn guardar(&mut self, nuevo: NuevoPresupuesto) -> Result<Presupuesto, ErrorFinanzas>;
    fn obtener(&self, id: PresupuestoId) -> Result<Option<Presupuesto>, ErrorFinanzas>;
    fn obtener_por_clave(
        &self,
        periodo: PeriodoMensual,
        categoria_id: CategoriaId,
        codigo_moneda: &str,
    ) -> Result<Option<Presupuesto>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Presupuesto>, ErrorFinanzas>;
    fn listar_por_periodo(
        &self,
        periodo: PeriodoMensual,
    ) -> Result<Vec<Presupuesto>, ErrorFinanzas>;
    fn actualizar(&mut self, presupuesto: Presupuesto) -> Result<Presupuesto, ErrorFinanzas>;
    fn eliminar(&mut self, id: PresupuestoId) -> Result<Presupuesto, ErrorFinanzas>;
    fn existe_con_categoria(&self, categoria_id: CategoriaId) -> Result<bool, ErrorFinanzas>;
    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas>;
}
