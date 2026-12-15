use gfp_dominio::entidades::{Categoria, CategoriaId, DireccionFlujo, NuevaCategoria};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn categorias(&self) -> &[Categoria] {
        &self.categorias
    }

    pub fn crear_categoria(
        &mut self,
        nombre: String,
        tipo: DireccionFlujo,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo = db.categorias();
            ServicioCategorias::crear(&mut repo, NuevaCategoria { nombre, tipo })
        })
    }

    pub fn actualizar_categoria(
        &mut self,
        id: CategoriaId,
        nombre: String,
        tipo: DireccionFlujo,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo = db.categorias();
            ServicioCategorias::actualizar(&mut repo, id, nombre, tipo)
        })
    }

    pub fn eliminar_categoria(
        &mut self,
        id: CategoriaId,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_cat = db.categorias();
            let repo_mov = db.movimientos();
            let repo_pres = db.presupuestos();
            ServicioCategorias::eliminar(&mut repo_cat, &repo_mov, &repo_pres, id)
        })
    }
}
