#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dinero {
    pub monto: i64,
    pub moneda: Moneda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moneda {
    pub codigo: String,
    pub decimales: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DireccionFlujo {
    Entrada,
    Salida,
}
