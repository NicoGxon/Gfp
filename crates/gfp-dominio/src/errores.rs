use std::error::Error;
use std::fmt;

use crate::entidades::{
    CategoriaId, CuentaId, DireccionFlujo, MovimientoId, PeriodoMensual, PresupuestoId,
};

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
    PeriodoInvalido {
        anio: i32,
        mes: u8,
    },
    PresupuestoNoEncontrado(PresupuestoId),
    PresupuestoDuplicado {
        periodo: PeriodoMensual,
        categoria_id: CategoriaId,
        moneda_codigo: String,
    },
    MismoPeriodoCopia(PeriodoMensual),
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
    CuotasInvalidas(u16),
    CuotasSoloEnTarjetaCredito,
    DeudaNoElegible(MovimientoId),
    DeudaCuentaIncompatible {
        deuda_id: MovimientoId,
        esperada: CuentaId,
        recibida: CuentaId,
    },
    DeudaConPagosVinculados(MovimientoId),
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
                    "No se pueden modificar los decimales de la moneda '{}' porque está en uso por cuentas o presupuestos",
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
            Self::PeriodoInvalido { anio, mes } => write!(
                f,
                "El período {:04}-{:02} es inválido; el mes debe estar entre 1 y 12",
                anio, mes
            ),
            Self::PresupuestoNoEncontrado(id) => write!(f, "Presupuesto {} no encontrado", id),
            Self::PresupuestoDuplicado {
                periodo,
                categoria_id,
                moneda_codigo,
            } => write!(
                f,
                "Ya existe un presupuesto para la categoría {} en {} ({})",
                categoria_id, periodo, moneda_codigo
            ),
            Self::MismoPeriodoCopia(periodo) => write!(
                f,
                "No se puede copiar el presupuesto de {} sobre el mismo período",
                periodo
            ),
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
            Self::CuotasInvalidas(cuotas) => write!(
                f,
                "El número de cuotas ({}) es inválido; debe ser mayor que cero",
                cuotas
            ),
            Self::CuotasSoloEnTarjetaCredito => write!(
                f,
                "Las cuotas solo se pueden configurar en gastos de tarjetas de crédito"
            ),
            Self::DeudaNoElegible(id) => write!(
                f,
                "El movimiento {} no es una deuda pendiente de tarjeta de crédito elegible para vincular pagos",
                id
            ),
            Self::DeudaCuentaIncompatible {
                deuda_id,
                esperada,
                recibida,
            } => write!(
                f,
                "La deuda {} pertenece a la cuenta {} y no coincide con la cuenta destino {}",
                deuda_id, esperada, recibida
            ),
            Self::DeudaConPagosVinculados(id) => write!(
                f,
                "No se puede modificar la cuenta/tipo ni eliminar la deuda {} porque tiene pagos vinculados",
                id
            ),
            Self::Persistencia(detalle) => write!(f, "Error de persistencia: {}", detalle),
        }
    }
}

impl Error for ErrorFinanzas {}
