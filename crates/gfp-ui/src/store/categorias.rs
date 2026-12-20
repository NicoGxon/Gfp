use gfp_dominio::entidades::{Categoria, CategoriaId, DireccionFlujo, NuevaCategoria};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn categorias(&self) -> &[Categoria] {
        &self.categorias
    }

    pub fn existe_categoria(&self, id: CategoriaId) -> bool {
        self.categorias_por_id.contains_key(&id)
    }

    pub fn crear_categoria(
        &mut self,
        nombre: String,
        tipo: DireccionFlujo,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        let cat = self.ejecutar_mutacion("crear_categoria", cx, |db| {
            let mut repo = db.categorias();
            ServicioCategorias::crear(&mut repo, NuevaCategoria { nombre, tipo })
        })?;
        tracing::info!(id = %cat.id, tipo = ?cat.tipo, "Categoría creada");
        Ok(cat)
    }

    pub fn actualizar_categoria(
        &mut self,
        id: CategoriaId,
        nombre: String,
        tipo: DireccionFlujo,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        let cat = self.ejecutar_mutacion("actualizar_categoria", cx, |db| {
            let mut repo = db.categorias();
            ServicioCategorias::actualizar(&mut repo, id, nombre, tipo)
        })?;
        tracing::info!(id = %cat.id, tipo = ?cat.tipo, "Categoría actualizada");
        Ok(cat)
    }

    pub fn eliminar_categoria(
        &mut self,
        id: CategoriaId,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        let cat = self.ejecutar_mutacion("eliminar_categoria", cx, |db| {
            let mut repo_cat = db.categorias();
            let repo_mov = db.movimientos();
            let repo_pres = db.presupuestos();
            ServicioCategorias::eliminar(&mut repo_cat, &repo_mov, &repo_pres, id)
        })?;
        tracing::info!(id = %cat.id, tipo = ?cat.tipo, "Categoría eliminada");
        Ok(cat)
    }
}
