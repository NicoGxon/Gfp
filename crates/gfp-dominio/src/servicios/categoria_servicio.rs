use crate::entidades::{Categoria, DireccionFlujo};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCategorias, RepositorioMovimientos};

pub struct ServicioCategorias;

impl ServicioCategorias {
    pub fn crear<R: RepositorioCategorias>(
        repo: &mut R,
        categoria: Categoria,
    ) -> Result<Categoria, ErrorFinanzas> {
        if repo.existe(&categoria.id)? {
            return Err(ErrorFinanzas::CategoriaYaExiste(categoria.id));
        }
        repo.guardar(categoria)
    }

    pub fn obtener<R: RepositorioCategorias>(
        repo: &R,
        id: &str,
    ) -> Result<Option<Categoria>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn listar<R: RepositorioCategorias>(repo: &R) -> Result<Vec<Categoria>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn actualizar<R: RepositorioCategorias>(
        repo: &mut R,
        id: &str,
        nombre: String,
        tipo: DireccionFlujo,
    ) -> Result<Categoria, ErrorFinanzas> {
        let mut categoria = repo
            .obtener(id)?
            .ok_or_else(|| ErrorFinanzas::CategoriaNoEncontrada(id.to_string()))?;
        categoria.nombre = nombre;
        categoria.tipo = tipo;
        repo.actualizar(categoria)
    }

    pub fn eliminar<C: RepositorioCategorias, M: RepositorioMovimientos>(
        repo_categorias: &mut C,
        repo_movimientos: &M,
        id: &str,
    ) -> Result<Categoria, ErrorFinanzas> {
        if !repo_categorias.existe(id)? {
            return Err(ErrorFinanzas::CategoriaNoEncontrada(id.to_string()));
        }
        if repo_movimientos.existe_con_categoria(id)? {
            return Err(ErrorFinanzas::CategoriaEnUso(id.to_string()));
        }
        repo_categorias.eliminar(id)
    }
}
