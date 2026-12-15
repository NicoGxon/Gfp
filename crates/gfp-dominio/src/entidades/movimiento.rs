use std::fmt;

use chrono::NaiveDate;

use super::{CategoriaId, CuentaId, Dinero, DireccionFlujo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MovimientoId(pub i64);

impl fmt::Display for MovimientoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClasificacionTransaccion {
    Ingreso,
    Gasto,
    Transferencia,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoTransaccion {
    Pendiente,
    Completado,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    pub id: MovimientoId,
    pub fecha: NaiveDate,
    pub monto: Dinero,
    pub cuenta_id: CuentaId,
    pub categoria_id: Option<CategoriaId>,
    pub transaccion: ClasificacionTransaccion,
    pub tipo: DireccionFlujo,
    pub descripcion: String,
    pub estado: EstadoTransaccion,
    pub movimiento_asociado_id: Option<MovimientoId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevoMovimiento {
    pub fecha: NaiveDate,
    pub monto: Dinero,
    pub cuenta_id: CuentaId,
    pub categoria_id: Option<CategoriaId>,
    pub transaccion: ClasificacionTransaccion,
    pub tipo: DireccionFlujo,
    pub descripcion: String,
    pub estado: EstadoTransaccion,
    pub movimiento_asociado_id: Option<MovimientoId>,
}
