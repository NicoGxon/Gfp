pub mod catalogos;
pub mod configuracion;
pub mod cuentas;
pub mod movimientos;
pub mod presupuesto;
pub mod resumen;

pub use catalogos::CatalogosView;
pub use configuracion::abrir_dialog_configuracion;
pub use cuentas::CuentasView;
pub use movimientos::MovimientosView;
pub use presupuesto::PresupuestoView;
pub use resumen::{ResumenEvent, ResumenView};
