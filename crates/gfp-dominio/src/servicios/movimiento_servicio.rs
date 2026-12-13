use crate::entidades::{
    CategoriaId, ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo, EstadoTransaccion,
    Movimiento, MovimientoId, NaiveDate, NuevoMovimiento,
};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCategorias, RepositorioCuentas, RepositorioMovimientos};

#[derive(Debug, Clone)]
pub struct SolicitudMovimiento {
    pub cuenta_id: CuentaId,
    pub categoria_id: Option<CategoriaId>,
    pub fecha: NaiveDate,
    pub monto: Dinero,
    pub transaccion: ClasificacionTransaccion,
    pub tipo: DireccionFlujo,
    pub descripcion: String,
    pub estado: EstadoTransaccion,
}

pub struct ServicioMovimientos;

impl ServicioMovimientos {
    pub fn registrar<C, Cat, M>(
        repo_cuentas: &mut C,
        repo_categorias: &Cat,
        repo_movimientos: &mut M,
        solicitud: SolicitudMovimiento,
    ) -> Result<Movimiento, ErrorFinanzas>
    where
        C: RepositorioCuentas,
        Cat: RepositorioCategorias,
        M: RepositorioMovimientos,
    {
        if let Some(cat_id) = solicitud.categoria_id {
            let categoria = repo_categorias
                .obtener(cat_id)?
                .ok_or(ErrorFinanzas::CategoriaNoEncontrada(cat_id))?;
            if categoria.tipo != solicitud.tipo {
                return Err(ErrorFinanzas::CategoriaIncompatible {
                    categoria_id: cat_id,
                    esperado: categoria.tipo,
                    recibido: solicitud.tipo,
                });
            }
        }

        Self::registrar_interno(repo_cuentas, repo_movimientos, solicitud, None)
    }

    pub(crate) fn registrar_interno<C: RepositorioCuentas, M: RepositorioMovimientos>(
        repo_cuentas: &mut C,
        repo_movimientos: &mut M,
        solicitud: SolicitudMovimiento,
        movimiento_asociado_id: Option<MovimientoId>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        if solicitud.monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(solicitud.monto.monto));
        }

        let mut cuenta = repo_cuentas
            .obtener(solicitud.cuenta_id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(solicitud.cuenta_id))?;

        if solicitud.estado == EstadoTransaccion::Completado {
            cuenta.aplicar_flujo(&solicitud.monto, &solicitud.tipo)?;
            repo_cuentas.actualizar(cuenta)?;
        } else {
            cuenta.validar_moneda(&solicitud.monto.moneda)?;
        }

        let nuevo = NuevoMovimiento {
            fecha: solicitud.fecha,
            monto: solicitud.monto,
            cuenta_id: solicitud.cuenta_id,
            categoria_id: solicitud.categoria_id,
            transaccion: solicitud.transaccion,
            tipo: solicitud.tipo,
            descripcion: solicitud.descripcion,
            estado: solicitud.estado,
            movimiento_asociado_id,
        };

        repo_movimientos.guardar(nuevo)
    }

    pub fn listar<M: RepositorioMovimientos>(repo: &M) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn listar_por_cuenta<M: RepositorioMovimientos>(
        repo: &M,
        cuenta_id: CuentaId,
    ) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar_por_cuenta(cuenta_id)
    }

    pub fn obtener<M: RepositorioMovimientos>(
        repo: &M,
        id: MovimientoId,
    ) -> Result<Option<Movimiento>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn actualizar<C, Cat, M>(
        repo_cuentas: &mut C,
        repo_categorias: &Cat,
        repo_movimientos: &mut M,
        id: MovimientoId,
        solicitud: SolicitudMovimiento,
    ) -> Result<Movimiento, ErrorFinanzas>
    where
        C: RepositorioCuentas,
        Cat: RepositorioCategorias,
        M: RepositorioMovimientos,
    {
        if solicitud.monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(solicitud.monto.monto));
        }

        if let Some(cat_id) = solicitud.categoria_id {
            let categoria = repo_categorias
                .obtener(cat_id)?
                .ok_or(ErrorFinanzas::CategoriaNoEncontrada(cat_id))?;
            if categoria.tipo != solicitud.tipo {
                return Err(ErrorFinanzas::CategoriaIncompatible {
                    categoria_id: cat_id,
                    esperado: categoria.tipo,
                    recibido: solicitud.tipo,
                });
            }
        }

        let anterior = repo_movimientos
            .obtener(id)?
            .ok_or(ErrorFinanzas::MovimientoNoEncontrado(id))?;

        if anterior.estado == EstadoTransaccion::Completado {
            let mut cta_anterior = repo_cuentas
                .obtener(anterior.cuenta_id)?
                .ok_or(ErrorFinanzas::CuentaNoEncontrada(anterior.cuenta_id))?;
            cta_anterior.aplicar_flujo(&anterior.monto, &flujo_inverso(&anterior.tipo))?;
            repo_cuentas.actualizar(cta_anterior)?;
        }

        let mut cta_nueva = repo_cuentas
            .obtener(solicitud.cuenta_id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(solicitud.cuenta_id))?;

        if solicitud.estado == EstadoTransaccion::Completado {
            cta_nueva.aplicar_flujo(&solicitud.monto, &solicitud.tipo)?;
            repo_cuentas.actualizar(cta_nueva)?;
        } else {
            cta_nueva.validar_moneda(&solicitud.monto.moneda)?;
        }

        repo_movimientos.actualizar(Movimiento {
            id,
            fecha: solicitud.fecha,
            monto: solicitud.monto,
            cuenta_id: solicitud.cuenta_id,
            categoria_id: solicitud.categoria_id,
            transaccion: solicitud.transaccion,
            tipo: solicitud.tipo,
            descripcion: solicitud.descripcion,
            estado: solicitud.estado,
            movimiento_asociado_id: anterior.movimiento_asociado_id,
        })
    }

    pub fn eliminar<C: RepositorioCuentas, M: RepositorioMovimientos>(
        repo_cuentas: &mut C,
        repo_movimientos: &mut M,
        id: MovimientoId,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let anterior = repo_movimientos
            .obtener(id)?
            .ok_or(ErrorFinanzas::MovimientoNoEncontrado(id))?;

        let asociado = match anterior.movimiento_asociado_id {
            Some(asociado_id) if asociado_id != id => repo_movimientos.obtener(asociado_id)?,
            _ => None,
        };

        if anterior.estado == EstadoTransaccion::Completado {
            let mut cuenta = repo_cuentas
                .obtener(anterior.cuenta_id)?
                .ok_or(ErrorFinanzas::CuentaNoEncontrada(anterior.cuenta_id))?;
            cuenta.aplicar_flujo(&anterior.monto, &flujo_inverso(&anterior.tipo))?;
            repo_cuentas.actualizar(cuenta)?;
        }

        if let Some(ref mov_asociado) = asociado {
            if mov_asociado.estado == EstadoTransaccion::Completado {
                let mut cuenta = repo_cuentas
                    .obtener(mov_asociado.cuenta_id)?
                    .ok_or(ErrorFinanzas::CuentaNoEncontrada(mov_asociado.cuenta_id))?;
                cuenta.aplicar_flujo(&mov_asociado.monto, &flujo_inverso(&mov_asociado.tipo))?;
                repo_cuentas.actualizar(cuenta)?;
            }
        }

        let eliminado = repo_movimientos.eliminar(id)?;

        if let Some(mov_asociado) = asociado {
            repo_movimientos.eliminar(mov_asociado.id)?;
        }

        Ok(eliminado)
    }
}

fn flujo_inverso(flujo: &DireccionFlujo) -> DireccionFlujo {
    match flujo {
        DireccionFlujo::Entrada => DireccionFlujo::Salida,
        DireccionFlujo::Salida => DireccionFlujo::Entrada,
    }
}
