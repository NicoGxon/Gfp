pub mod configuracion;
pub mod directorio;

pub use configuracion::{
    AparienciaConfig, Configuracion, DiasRetencion, EstiloBordes, FormatoConfig, FormatoFecha,
    FormatoNumero, NivelLog, RegistroConfig, TamanoFuente, VistaInicial,
};
pub use directorio::DirectorioApp;
