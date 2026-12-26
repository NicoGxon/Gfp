pub mod configuracion;
pub mod directorio;

pub use configuracion::{
    ActualizacionesConfig, AparienciaConfig, Configuracion, DiasRetencion, EfectoFondo,
    EstiloBordes, FormatoConfig, FormatoFecha, FormatoNumero, NivelLog, OpacidadVentana,
    Preferencias, RegistroConfig, TamanoFuente, VistaInicial,
};
pub use directorio::DirectorioApp;
