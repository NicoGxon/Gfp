pub mod configuracion;
pub mod directorio;

pub use configuracion::{
    AparienciaConfig, Configuracion, EstiloBordes, FormatoConfig, FormatoFecha, FormatoNumero,
    TamanoFuente, VistaInicial,
};
pub use directorio::DirectorioApp;
