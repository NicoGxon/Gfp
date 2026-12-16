use gfp_dominio::entidades::{
    ClasificacionTransaccion, EstadoTransaccion, Movimiento, PeriodoMensual,
};

use crate::format::formatear_periodo;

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
    fn etiqueta(&self) -> String {
        format!(
            "{} · {}",
            formatear_periodo(self.periodo),
            self.codigo_moneda
        )
    }

    fn contiene(&self, movimiento: &Movimiento) -> bool {
        self.periodo.contiene_fecha(movimiento.fecha)
            && self.codigo_moneda == movimiento.monto.moneda.codigo
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiltroMovimientos {
    pub mes: FiltroMensual,
    pub solo_pendientes: bool,
}

impl FiltroMovimientos {
    fn contiene(&self, movimiento: &Movimiento) -> bool {
        self.mes.contiene(movimiento)
            && (!self.solo_pendientes
                || (movimiento.estado == EstadoTransaccion::Pendiente
                    && movimiento.transaccion != ClasificacionTransaccion::Transferencia))
    }
}
