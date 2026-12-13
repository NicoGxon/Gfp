use crate::entidades::Moneda;
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCuentas, RepositorioMonedas};

pub struct ServicioMonedas;

impl ServicioMonedas {
    pub fn crear<R: RepositorioMonedas>(
        repo: &mut R,
        moneda: Moneda,
    ) -> Result<Moneda, ErrorFinanzas> {
        if repo.existe(&moneda.codigo)? {
            return Err(ErrorFinanzas::MonedaYaExiste(moneda.codigo));
        }
        repo.guardar(moneda)
    }

    pub fn obtener<R: RepositorioMonedas>(
        repo: &R,
        codigo: &str,
    ) -> Result<Option<Moneda>, ErrorFinanzas> {
        repo.obtener(codigo)
    }

    pub fn listar<R: RepositorioMonedas>(repo: &R) -> Result<Vec<Moneda>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn actualizar<M: RepositorioMonedas, C: RepositorioCuentas>(
        repo_monedas: &mut M,
        repo_cuentas: &C,
        codigo: &str,
        decimales: u8,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mut moneda = repo_monedas
            .obtener(codigo)?
            .ok_or_else(|| ErrorFinanzas::MonedaNoEncontrada(codigo.to_string()))?;
        if moneda.decimales != decimales && repo_cuentas.existe_con_moneda(codigo)? {
            return Err(ErrorFinanzas::DecimalesMonedaEnUso(codigo.to_string()));
        }
        moneda.decimales = decimales;
        repo_monedas.actualizar(moneda)
    }

    pub fn eliminar<M: RepositorioMonedas, C: RepositorioCuentas>(
        repo_monedas: &mut M,
        repo_cuentas: &C,
        codigo: &str,
    ) -> Result<Moneda, ErrorFinanzas> {
        if !repo_monedas.existe(codigo)? {
            return Err(ErrorFinanzas::MonedaNoEncontrada(codigo.to_string()));
        }
        if repo_cuentas.existe_con_moneda(codigo)? {
            return Err(ErrorFinanzas::MonedaEnUso(codigo.to_string()));
        }
        repo_monedas.eliminar(codigo)
    }
}
