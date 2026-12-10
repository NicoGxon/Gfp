use std::error::Error;
use std::fmt;

use crate::entidades::DireccionFlujo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorFinanzas {
    MonedaYaExiste(String),
    MonedaNoEncontrada(String),
    MonedaEnUso(String),
    CategoriaYaExiste(String),
    CategoriaNoEncontrada(String),
    CategoriaEnUso(String),
    CategoriaIncompatible {
        categoria_id: String,
        esperado: DireccionFlujo,
        recibido: DireccionFlujo,
    },
    CuentaYaExiste(String),
    CuentaNoEncontrada(String),
    MonedaIncompatible {
        esperada: String,
        recibida: String,
    },
    MontoInvalido(i64),
    DesbordamientoMonto,
    SaldoInsuficiente {
        cuenta_id: String,
        saldo_actual: i64,
        monto_requerido: i64,
    },
    MismaCuentaTransferencia(String),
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
            Self::CategoriaYaExiste(id) => write!(f, "La categoría '{}' ya existe", id),
            Self::CategoriaNoEncontrada(id) => write!(f, "Categoría '{}' no encontrada", id),
            Self::CategoriaEnUso(id) => {
                write!(
                    f,
                    "No se puede eliminar la categoría '{}' porque está en uso",
                    id
                )
            }
            Self::CategoriaIncompatible {
                categoria_id,
                esperado,
                recibido,
            } => write!(
                f,
                "La categoría '{}' es de tipo {:?} pero el movimiento es {:?}",
                categoria_id, esperado, recibido
            ),
            Self::CuentaYaExiste(id) => write!(f, "La cuenta '{}' ya existe", id),
            Self::CuentaNoEncontrada(id) => write!(f, "Cuenta '{}' no encontrada", id),
            Self::MonedaIncompatible { esperada, recibida } => write!(
                f,
                "Moneda incompatible: se esperaba '{}' y se recibió '{}'",
                esperada, recibida
            ),
            Self::MontoInvalido(monto) => {
                write!(f, "El monto {} es inválido; debe ser mayor que cero", monto)
            }
            Self::DesbordamientoMonto => {
                write!(f, "La operación excede el límite numérico permitido para el saldo")
            }
            Self::SaldoInsuficiente {
                cuenta_id,
                saldo_actual,
                monto_requerido,
            } => write!(
                f,
                "Saldo insuficiente en cuenta '{}': saldo {}, requerido {}",
                cuenta_id, saldo_actual, monto_requerido
            ),
            Self::MismaCuentaTransferencia(id) => {
                write!(f, "No se puede transferir a la misma cuenta '{}'", id)
            }
            Self::Persistencia(detalle) => write!(f, "Error de persistencia: {}", detalle),
        }
    }
}

impl Error for ErrorFinanzas {}
