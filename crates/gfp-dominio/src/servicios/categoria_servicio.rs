use crate::entidades::{Categoria, CategoriaId, DireccionFlujo, NuevaCategoria};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{
    RepositorioCategorias, RepositorioMovimientos, RepositorioPresupuestos,
};

pub struct ServicioCategorias;

impl ServicioCategorias {
    pub fn crear<R: RepositorioCategorias>(
        repo: &mut R,
        nueva: NuevaCategoria,
    ) -> Result<Categoria, ErrorFinanzas> {
        repo.guardar(nueva)
    }

    pub fn obtener<R: RepositorioCategorias>(
        repo: &R,
        id: CategoriaId,
    ) -> Result<Option<Categoria>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn listar<R: RepositorioCategorias>(repo: &R) -> Result<Vec<Categoria>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn actualizar<R: RepositorioCategorias>(
        repo: &mut R,
        id: CategoriaId,
        nombre: String,
        tipo: DireccionFlujo,
    ) -> Result<Categoria, ErrorFinanzas> {
        let mut categoria = repo
            .obtener(id)?
            .ok_or(ErrorFinanzas::CategoriaNoEncontrada(id))?;
        categoria.nombre = nombre;
        categoria.tipo = tipo;
        repo.actualizar(categoria)
    }

    pub fn eliminar<
        C: RepositorioCategorias,
        M: RepositorioMovimientos,
        P: RepositorioPresupuestos,
    >(
        repo_categorias: &mut C,
        repo_movimientos: &M,
        repo_presupuestos: &P,
        id: CategoriaId,
    ) -> Result<Categoria, ErrorFinanzas> {
        if !repo_categorias.existe(id)? {
            return Err(ErrorFinanzas::CategoriaNoEncontrada(id));
        }
        if repo_movimientos.existe_con_categoria(id)?
            || repo_presupuestos.existe_con_categoria(id)?
        {
            return Err(ErrorFinanzas::CategoriaEnUso(id));
        }
        repo_categorias.eliminar(id)
    }
}
