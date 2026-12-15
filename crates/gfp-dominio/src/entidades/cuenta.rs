use std::fmt;

use crate::errores::ErrorFinanzas;

use super::{Dinero, DireccionFlujo, Moneda};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CuentaId(pub i64);

impl fmt::Display for CuentaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipoCuenta {
    Efectivo,
    Banco,
    TarjetaCredito,
    Inversion,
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
