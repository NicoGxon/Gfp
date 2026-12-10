use crate::entidades::{
    ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, Movimiento, NaiveDate,
};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCategorias, RepositorioCuentas, RepositorioMovimientos};

#[derive(Debug, Clone)]
pub struct SolicitudMovimiento {
    pub cuenta_id: String,
    pub categoria_id: Option<String>,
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
        if let Some(ref cat_id) = solicitud.categoria_id {
            let categoria = repo_categorias
                .obtener(cat_id)?
                .ok_or_else(|| ErrorFinanzas::CategoriaNoEncontrada(cat_id.clone()))?;
            if categoria.tipo != solicitud.tipo {
                return Err(ErrorFinanzas::CategoriaIncompatible {
                    categoria_id: cat_id.clone(),
                    esperado: categoria.tipo,
                    recibido: solicitud.tipo,
                });
            }
        }

        Self::registrar_interno(repo_cuentas, repo_movimientos, solicitud)
    }

    pub(crate) fn registrar_interno<C: RepositorioCuentas, M: RepositorioMovimientos>(
        repo_cuentas: &mut C,
        repo_movimientos: &mut M,
        solicitud: SolicitudMovimiento,
    ) -> Result<Movimiento, ErrorFinanzas> {
        if solicitud.monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(solicitud.monto.monto));
        }

        let mut cuenta = repo_cuentas
            .obtener(&solicitud.cuenta_id)?
            .ok_or_else(|| ErrorFinanzas::CuentaNoEncontrada(solicitud.cuenta_id.clone()))?;

        if solicitud.estado == EstadoTransaccion::Completado {
            cuenta.aplicar_flujo(&solicitud.monto, &solicitud.tipo)?;
            repo_cuentas.actualizar(cuenta)?;
        } else {
            cuenta.validar_moneda(&solicitud.monto.moneda)?;
        }

        let movimiento = Movimiento {
            id: repo_movimientos.siguiente_id()?,
            fecha: solicitud.fecha,
            monto: solicitud.monto,
            cuenta_id: solicitud.cuenta_id,
            categoria_id: solicitud.categoria_id,
            transaccion: solicitud.transaccion,
            tipo: solicitud.tipo,
            descripcion: solicitud.descripcion,
            estado: solicitud.estado,
        };

        repo_movimientos.guardar(movimiento)
    }

    pub fn listar<M: RepositorioMovimientos>(repo: &M) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn listar_por_cuenta<M: RepositorioMovimientos>(
        repo: &M,
        cuenta_id: &str,
    ) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar_por_cuenta(cuenta_id)
    }
}
