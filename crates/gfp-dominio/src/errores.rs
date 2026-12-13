use std::error::Error;
use std::fmt;

use crate::entidades::{CategoriaId, CuentaId, DireccionFlujo, MovimientoId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorFinanzas {
    MonedaYaExiste(String),
    MonedaNoEncontrada(String),
    MonedaEnUso(String),
    DecimalesMonedaEnUso(String),
    CategoriaNoEncontrada(CategoriaId),
    CategoriaEnUso(CategoriaId),
    CategoriaIncompatible {
        categoria_id: CategoriaId,
        esperado: DireccionFlujo,
        recibido: DireccionFlujo,
    },
    CuentaNoEncontrada(CuentaId),
    MovimientoNoEncontrado(MovimientoId),
    MonedaIncompatible {
        esperada: String,
        recibida: String,
    },
    MontoInvalido(i64),
    DesbordamientoMonto,
    SaldoInsuficiente {
        cuenta_id: CuentaId,
        saldo_actual: i64,
        monto_requerido: i64,
    },
    MismaCuentaTransferencia(CuentaId),
    Persistencia(String),
}

impl fmt::Display for ErrorFinanzas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MonedaYaExiste(codigo) => write!(f, "La moneda '{}' ya existe", codigo),
            Self::MonedaNoEncontrada(codigo) => write!(f, "Moneda '{}' no encontrada", codigo),
            Self::MonedaEnUso(codigo) => {
                write!(
                    f,
                    "No se puede eliminar la moneda '{}' porque está en uso",
                    codigo
                )
            }
            Self::DecimalesMonedaEnUso(codigo) => {
                write!(
                    f,
                    "No se pueden modificar los decimales de la moneda '{}' porque está en uso por una o más cuentas",
                    codigo
                )
            }
            Self::CategoriaNoEncontrada(id) => write!(f, "Categoría {} no encontrada", id),
            Self::CategoriaEnUso(id) => {
                write!(
                    f,
                    "No se puede eliminar la categoría {} porque está en uso",
                    id
                )
            }
            Self::CategoriaIncompatible {
                categoria_id,
                esperado,
                recibido,
            } => write!(
                f,
                "La categoría {} es de tipo {:?} pero el movimiento es {:?}",
                categoria_id, esperado, recibido
            ),
            Self::CuentaNoEncontrada(id) => write!(f, "Cuenta {} no encontrada", id),
            Self::MovimientoNoEncontrado(id) => write!(f, "Movimiento {} no encontrado", id),
            Self::MonedaIncompatible { esperada, recibida } => write!(
                f,
                "Moneda incompatible: se esperaba '{}' y se recibió '{}'",
                esperada, recibida
            ),
            Self::MontoInvalido(monto) => {
                write!(f, "El monto {} es inválido; debe ser mayor que cero", monto)
            }
            Self::DesbordamientoMonto => {
                write!(
                    f,
                    "La operación excede el límite numérico permitido para el saldo"
                )
            }
            Self::SaldoInsuficiente {
                cuenta_id,
                saldo_actual,
                monto_requerido,
            } => write!(
                f,
                "Saldo insuficiente en cuenta {}: saldo {}, requerido {}",
                cuenta_id, saldo_actual, monto_requerido
            ),
            Self::MismaCuentaTransferencia(id) => {
                write!(f, "No se puede transferir a la misma cuenta {}", id)
            }
            Self::Persistencia(detalle) => write!(f, "Error de persistencia: {}", detalle),
        }
    }
}

impl Error for ErrorFinanzas {}
