use crate::entidades::{
    ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo, EstadoTransaccion, Movimiento,
    MovimientoId, NaiveDate, TipoCuenta,
};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCuentas, RepositorioMovimientos};
use crate::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};

#[derive(Debug, Clone)]
pub struct SolicitudTransferencia {
    pub origen_id: CuentaId,
    pub destino_id: CuentaId,
    pub fecha: NaiveDate,
    pub monto: i64,
    pub descripcion: String,
    pub deuda_id: Option<MovimientoId>,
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
            .obtener(solicitud.origen_id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(solicitud.origen_id))?;

        let destino = repo_cuentas
            .obtener(solicitud.destino_id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(solicitud.destino_id))?;

        origen.validar_moneda(&destino.moneda)?;

        if origen.tipo != TipoCuenta::TarjetaCredito && origen.saldo < solicitud.monto {
            return Err(ErrorFinanzas::SaldoInsuficiente {
                cuenta_id: solicitud.origen_id,
                saldo_actual: origen.saldo,
                monto_requerido: solicitud.monto,
            });
        }

        if let Some(deuda_id) = solicitud.deuda_id {
            if destino.tipo != TipoCuenta::TarjetaCredito {
                return Err(ErrorFinanzas::DeudaNoElegible(deuda_id));
            }
            let deuda = repo_movimientos
                .obtener(deuda_id)?
                .ok_or(ErrorFinanzas::MovimientoNoEncontrado(deuda_id))?;
            if deuda.cuenta_id != destino.id {
                return Err(ErrorFinanzas::DeudaCuentaIncompatible {
                    deuda_id,
                    esperada: deuda.cuenta_id,
                    recibida: destino.id,
                });
            }
            if deuda.transaccion != ClasificacionTransaccion::Gasto
                || deuda.tipo != DireccionFlujo::Salida
                || deuda.estado != EstadoTransaccion::Pendiente
                || deuda.deuda_id.is_some()
            {
                return Err(ErrorFinanzas::DeudaNoElegible(deuda_id));
            }
        }

        let descripcion_limpia = solicitud.descripcion.trim();
        let desc_salida = if descripcion_limpia.is_empty() {
            format!("Transferencia hacia {}", destino.nombre)
        } else {
            format!("Transferencia hacia {}: {}", destino.nombre, descripcion_limpia)
        };
        let desc_entrada = if descripcion_limpia.is_empty() {
            format!("Transferencia desde {}", origen.nombre)
        } else {
            format!("Transferencia desde {}: {}", origen.nombre, descripcion_limpia)
        };

        let mut mov_salida = ServicioMovimientos::registrar_interno(
            repo_cuentas,
            repo_movimientos,
            SolicitudMovimiento {
                cuenta_id: solicitud.origen_id,
                categoria_id: None,
                fecha: solicitud.fecha,
                monto: Dinero {
                    monto: solicitud.monto,
                    moneda: origen.moneda,
                },
                transaccion: ClasificacionTransaccion::Transferencia,
                tipo: DireccionFlujo::Salida,
                descripcion: desc_salida,
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
            None,
            None,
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
                descripcion: desc_entrada,
                estado: EstadoTransaccion::Completado,
                cuotas_totales: None,
            },
            Some(mov_salida.id),
            solicitud.deuda_id,
        )?;

        mov_salida.movimiento_asociado_id = Some(mov_entrada.id);
        let mov_salida = repo_movimientos.actualizar(mov_salida)?;

        if let Some(deuda_id) = solicitud.deuda_id {
            ServicioMovimientos::sincronizar_estado_deuda(repo_movimientos, deuda_id)?;
        }

        Ok((mov_salida, mov_entrada))
    }
}
