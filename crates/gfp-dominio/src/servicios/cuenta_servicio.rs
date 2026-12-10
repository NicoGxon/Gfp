use crate::entidades::{Cuenta, CuentaId, NuevaCuenta, TipoCuenta};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCuentas, RepositorioMonedas};

pub struct ServicioCuentas;

impl ServicioCuentas {
    pub fn crear<C: RepositorioCuentas, M: RepositorioMonedas>(
        repo_cuentas: &mut C,
        repo_monedas: &M,
        nueva: NuevaCuenta,
    ) -> Result<Cuenta, ErrorFinanzas> {
        if !repo_monedas.existe(&nueva.moneda.codigo)? {
            return Err(ErrorFinanzas::MonedaNoEncontrada(nueva.moneda.codigo));
        }
        repo_cuentas.guardar(nueva)
    }

    pub fn obtener<C: RepositorioCuentas>(
        repo: &C,
        id: CuentaId,
    ) -> Result<Option<Cuenta>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn listar<C: RepositorioCuentas>(repo: &C) -> Result<Vec<Cuenta>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn actualizar<C: RepositorioCuentas>(
        repo: &mut C,
        id: CuentaId,
        nombre: String,
        tipo: TipoCuenta,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let mut cuenta = repo
            .obtener(id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(id))?;
        cuenta.nombre = nombre;
        cuenta.tipo = tipo;
        repo.actualizar(cuenta)
    }

    pub fn eliminar<C: RepositorioCuentas>(
        repo: &mut C,
        id: CuentaId,
    ) -> Result<Cuenta, ErrorFinanzas> {
        repo.eliminar(id)
    }
}
