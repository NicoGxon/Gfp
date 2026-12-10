use crate::entidades::{
    ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, Movimiento, NaiveDate,
    TipoCuenta,
};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCuentas, RepositorioMovimientos};
use crate::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};

#[derive(Debug, Clone)]
pub struct SolicitudTransferencia {
    pub origen_id: String,
    pub destino_id: String,
    pub fecha: NaiveDate,
    pub monto: i64,
    pub descripcion: String,
}

pub struct ServicioTransferencias;

impl ServicioTransferencias {
    pub fn transferir<C: RepositorioCuentas, M: RepositorioMovimientos>(
        repo_cuentas: &mut C,
        repo_movimientos: &mut M,
        solicitud: SolicitudTransferencia,
    ) -> Result<(Movimiento, Movimiento), ErrorFinanzas> {
        if solicitud.origen_id == solicitud.destino_id {
            return Err(ErrorFinanzas::MismaCuentaTransferencia(solicitud.origen_id));
        }
        if solicitud.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(solicitud.monto));
        }

        let origen = repo_cuentas
            .obtener(&solicitud.origen_id)?
            .ok_or_else(|| ErrorFinanzas::CuentaNoEncontrada(solicitud.origen_id.clone()))?;

        let destino = repo_cuentas
            .obtener(&solicitud.destino_id)?
            .ok_or_else(|| ErrorFinanzas::CuentaNoEncontrada(solicitud.destino_id.clone()))?;

        origen.validar_moneda(&destino.moneda)?;

        if origen.tipo != TipoCuenta::TarjetaCredito && origen.saldo < solicitud.monto {
            return Err(ErrorFinanzas::SaldoInsuficiente {
                cuenta_id: solicitud.origen_id,
                saldo_actual: origen.saldo,
                monto_requerido: solicitud.monto,
            });
        }

        let mov_salida = ServicioMovimientos::registrar_interno(
            repo_cuentas,
            repo_movimientos,
            SolicitudMovimiento {
                cuenta_id: solicitud.origen_id.clone(),
                categoria_id: None,
                fecha: solicitud.fecha,
                monto: Dinero {
                    monto: solicitud.monto,
                    moneda: origen.moneda,
                },
                transaccion: ClasificacionTransaccion::Transferencia,
                tipo: DireccionFlujo::Salida,
                descripcion: format!(
                    "Transferencia hacia {}: {}",
                    solicitud.destino_id, solicitud.descripcion
                ),
                estado: EstadoTransaccion::Completado,
            },
        )?;

        let mov_entrada = ServicioMovimientos::registrar_interno(
            repo_cuentas,
            repo_movimientos,
            SolicitudMovimiento {
                cuenta_id: solicitud.destino_id,
                categoria_id: None,
                fecha: solicitud.fecha,
                monto: Dinero {
                    monto: solicitud.monto,
                    moneda: destino.moneda,
                },
                transaccion: ClasificacionTransaccion::Transferencia,
                tipo: DireccionFlujo::Entrada,
                descripcion: format!(
                    "Transferencia desde {}: {}",
                    solicitud.origen_id, solicitud.descripcion
                ),
                estado: EstadoTransaccion::Completado,
            },
        )?;

        Ok((mov_salida, mov_entrada))
    }
}
