use gfp_dominio::entidades::{Movimiento, PeriodoMensual};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiltroMensual {
    pub periodo: PeriodoMensual,
    pub codigo_moneda: String,
}

impl FiltroMensual {
    fn contiene(&self, movimiento: &Movimiento) -> bool {
        self.periodo.contiene_fecha(movimiento.fecha)
            && self.codigo_moneda == movimiento.monto.moneda.codigo
    }
}
