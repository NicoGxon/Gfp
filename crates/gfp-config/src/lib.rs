pub mod configuracion;
pub mod directorio;

pub use configuracion::{
    ActualizacionesConfig, AparienciaConfig, Configuracion, DiasRetencion, EstiloBordes,
    FormatoConfig, FormatoFecha, FormatoNumero, NivelLog, RegistroConfig, TamanoFuente,
    VistaInicial,
};
pub use directorio::DirectorioApp;
