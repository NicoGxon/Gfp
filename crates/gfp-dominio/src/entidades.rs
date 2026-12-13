use std::fmt;

pub use chrono::NaiveDate;

use crate::errores::ErrorFinanzas;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CuentaId(pub i64);

impl fmt::Display for CuentaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CategoriaId(pub i64);

impl fmt::Display for CategoriaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MovimientoId(pub i64);

impl fmt::Display for MovimientoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    pub id: CategoriaId,
    pub nombre: String,
    pub tipo: DireccionFlujo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaCategoria {
    pub nombre: String,
    pub tipo: DireccionFlujo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cuenta {
    pub id: CuentaId,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: Moneda,
    pub saldo: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaCuenta {
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: Moneda,
    pub saldo: i64,
}

impl Cuenta {
    pub fn validar_moneda(&self, moneda: &Moneda) -> Result<(), ErrorFinanzas> {
        if self.moneda.codigo != moneda.codigo {
            return Err(ErrorFinanzas::MonedaIncompatible {
                esperada: self.moneda.codigo.clone(),
                recibida: moneda.codigo.clone(),
            });
        }
        Ok(())
    }

    pub fn aplicar_flujo(
        &mut self,
        monto: &Dinero,
        tipo: &DireccionFlujo,
    ) -> Result<(), ErrorFinanzas> {
        if monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(monto.monto));
        }
        self.validar_moneda(&monto.moneda)?;

        match tipo {
            DireccionFlujo::Entrada => {
                self.saldo = self
                    .saldo
                    .checked_add(monto.monto)
                    .ok_or(ErrorFinanzas::DesbordamientoMonto)?;
            }
            DireccionFlujo::Salida => {
                if self.tipo != TipoCuenta::TarjetaCredito && self.saldo < monto.monto {
                    return Err(ErrorFinanzas::SaldoInsuficiente {
                        cuenta_id: self.id,
                        saldo_actual: self.saldo,
                        monto_requerido: monto.monto,
                    });
                }
                self.saldo = self
                    .saldo
                    .checked_sub(monto.monto)
                    .ok_or(ErrorFinanzas::DesbordamientoMonto)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dinero {
    pub monto: i64,
    pub moneda: Moneda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moneda {
    pub codigo: String,
    pub decimales: u8,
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
pub enum TipoCuenta {
    Efectivo,
    Banco,
    TarjetaCredito,
    Inversion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DireccionFlujo {
    Entrada,
    Salida,
}
