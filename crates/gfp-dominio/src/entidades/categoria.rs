use std::fmt;

use super::DireccionFlujo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CategoriaId(pub i64);

impl fmt::Display for CategoriaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    pub id: CategoriaId,
    pub nombre: String,
    pub tipo: DireccionFlujo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaCategoria {
    pub nombre: String,
    pub tipo: DireccionFlujo,
}
