use crate::entidades::{Cuenta, TipoCuenta};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCuentas, RepositorioMonedas};

pub struct ServicioCuentas;

impl ServicioCuentas {
    pub fn crear<C: RepositorioCuentas, M: RepositorioMonedas>(
        repo_cuentas: &mut C,
        repo_monedas: &M,
        cuenta: Cuenta,
    ) -> Result<Cuenta, ErrorFinanzas> {
        if repo_cuentas.existe(&cuenta.id)? {
            return Err(ErrorFinanzas::CuentaYaExiste(cuenta.id));
        }
        if !repo_monedas.existe(&cuenta.moneda.codigo)? {
            return Err(ErrorFinanzas::MonedaNoEncontrada(cuenta.moneda.codigo));
        }
        repo_cuentas.guardar(cuenta)
    }

    pub fn obtener<C: RepositorioCuentas>(
        repo: &C,
        id: &str,
    ) -> Result<Option<Cuenta>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn listar<C: RepositorioCuentas>(repo: &C) -> Result<Vec<Cuenta>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn actualizar<C: RepositorioCuentas>(
        repo: &mut C,
        id: &str,
        nombre: String,
        tipo: TipoCuenta,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let mut cuenta = repo
            .obtener(id)?
            .ok_or_else(|| ErrorFinanzas::CuentaNoEncontrada(id.to_string()))?;
        cuenta.nombre = nombre;
        cuenta.tipo = tipo;
        repo.actualizar(cuenta)
    }

    pub fn eliminar<C: RepositorioCuentas>(
        repo: &mut C,
        id: &str,
    ) -> Result<Cuenta, ErrorFinanzas> {
        repo.eliminar(id)
    }
}
