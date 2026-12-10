use crate::entidades::{Categoria, Cuenta, Moneda, Movimiento};
use crate::errores::ErrorFinanzas;

pub trait RepositorioMonedas {
    fn guardar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas>;
    fn obtener(&self, codigo: &str) -> Result<Option<Moneda>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Moneda>, ErrorFinanzas>;
    fn actualizar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas>;
    fn eliminar(&mut self, codigo: &str) -> Result<Moneda, ErrorFinanzas>;
    fn existe(&self, codigo: &str) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioCategorias {
    fn guardar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas>;
    fn obtener(&self, id: &str) -> Result<Option<Categoria>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Categoria>, ErrorFinanzas>;
    fn actualizar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas>;
    fn eliminar(&mut self, id: &str) -> Result<Categoria, ErrorFinanzas>;
    fn existe(&self, id: &str) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioCuentas {
    fn guardar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas>;
    fn obtener(&self, id: &str) -> Result<Option<Cuenta>, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Cuenta>, ErrorFinanzas>;
    fn actualizar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas>;
    fn eliminar(&mut self, id: &str) -> Result<Cuenta, ErrorFinanzas>;
    fn existe(&self, id: &str) -> Result<bool, ErrorFinanzas>;
    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas>;
}

pub trait RepositorioMovimientos {
    fn siguiente_id(&mut self) -> Result<String, ErrorFinanzas>;
    fn guardar(&mut self, movimiento: Movimiento) -> Result<Movimiento, ErrorFinanzas>;
    fn listar(&self) -> Result<Vec<Movimiento>, ErrorFinanzas>;
    fn listar_por_cuenta(&self, cuenta_id: &str) -> Result<Vec<Movimiento>, ErrorFinanzas>;
    fn existe_con_categoria(&self, categoria_id: &str) -> Result<bool, ErrorFinanzas>;
}
