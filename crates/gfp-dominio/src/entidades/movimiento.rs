use std::fmt;

use chrono::NaiveDate;

use super::{CategoriaId, CuentaId, Dinero, DireccionFlujo, PeriodoMensual};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MovimientoId(pub i64);

impl fmt::Display for MovimientoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClasificacionTransaccion {
    Ingreso,
    Gasto,
    Transferencia,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoTransaccion {
    Pendiente,
    Completado,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    pub id: MovimientoId,
    pub fecha: NaiveDate,
    pub monto: Dinero,
    pub cuenta_id: CuentaId,
    pub categoria_id: Option<CategoriaId>,
    pub transaccion: ClasificacionTransaccion,
    pub tipo: DireccionFlujo,
    pub descripcion: String,
    pub estado: EstadoTransaccion,
    pub movimiento_asociado_id: Option<MovimientoId>,
    pub deuda_id: Option<MovimientoId>,
    pub cuotas_totales: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevoMovimiento {
    pub fecha: NaiveDate,
    pub monto: Dinero,
    pub cuenta_id: CuentaId,
    pub categoria_id: Option<CategoriaId>,
    pub transaccion: ClasificacionTransaccion,
    pub tipo: DireccionFlujo,
    pub descripcion: String,
    pub estado: EstadoTransaccion,
    pub movimiento_asociado_id: Option<MovimientoId>,
    pub deuda_id: Option<MovimientoId>,
    pub cuotas_totales: Option<u16>,
}

impl Movimiento {
    /// Primer período mensual de cobro de cuotas (el mes siguiente a la compra),
    /// ya que el registro de la compra aún no descuenta ninguna cuota pagada.
    pub fn periodo_inicio_cuotas(&self) -> Option<PeriodoMensual> {
        self.cuotas_totales
            .filter(|&c| c > 0)
            .map(|_| PeriodoMensual::desde_fecha(self.fecha).mes_siguiente())
    }

    /// Último período mensual estipulado por las cuotas (inclusive),
    /// contando las N cuotas a partir del mes siguiente a la compra;
    /// o el mismo mes de la fecha si no tiene cuotas configuradas.
    pub fn periodo_fin_estipulado(&self) -> PeriodoMensual {
        let inicio = PeriodoMensual::desde_fecha(self.fecha);
        match self.cuotas_totales {
            Some(cuotas) if cuotas > 0 => inicio.sumar_meses(u32::from(cuotas)),
            _ => inicio,
        }
    }

    /// Indica si un movimiento pendiente debe figurar en los pendientes del período indicado
    /// (desde el mes de la compra y durante todas las cuotas estipuladas por pagar).
    pub fn vigente_como_pendiente_en(&self, periodo: PeriodoMensual) -> bool {
        if self.estado != EstadoTransaccion::Pendiente
            || self.transaccion == ClasificacionTransaccion::Transferencia
        {
            return false;
        }
        let inicio = PeriodoMensual::desde_fecha(self.fecha);
        periodo >= inicio && periodo <= self.periodo_fin_estipulado()
    }

    /// Indica si el movimiento cumple las condiciones de una deuda pendiente elegible
    /// para recibir pagos vinculados (gasto de salida pendiente sin deuda padre).
    /// Quien invoca debe validar adicionalmente que la cuenta sea `TarjetaCredito`.
    pub fn es_deuda_pendiente_elegible(&self) -> bool {
        self.transaccion == ClasificacionTransaccion::Gasto
            && self.tipo == DireccionFlujo::Salida
            && self.estado == EstadoTransaccion::Pendiente
            && self.deuda_id.is_none()
    }
}

fn acotar_i64_no_negativo(valor: i128) -> i64 {
    valor.clamp(0, i128::from(i64::MAX)) as i64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgresoDeuda {
    pub monto_total: i64,
    pub monto_pagado: i64,
    pub saldo_pendiente: i64,
    pub excedente: i64,
    pub cuotas_pagadas: u16,
    pub cuotas_totales: Option<u16>,
}

impl ProgresoDeuda {
    pub fn calcular<'a>(
        deuda: &Movimiento,
        pagos: impl IntoIterator<Item = &'a Movimiento>,
    ) -> Self {
        let mut pagado_i128: i128 = 0;
        let mut cuotas_pagadas: u16 = 0;
        for pago in pagos {
            if pago.estado == EstadoTransaccion::Completado && pago.deuda_id == Some(deuda.id) {
                pagado_i128 += i128::from(pago.monto.monto.max(0));
                cuotas_pagadas = cuotas_pagadas.saturating_add(1);
            }
        }
        let total_i128 = i128::from(deuda.monto.monto.max(0));
        let saldo_pendiente = acotar_i64_no_negativo(total_i128 - pagado_i128);
        let excedente = acotar_i64_no_negativo(pagado_i128 - total_i128);
        let monto_pagado = acotar_i64_no_negativo(pagado_i128);

        Self {
            monto_total: deuda.monto.monto,
            monto_pagado,
            saldo_pendiente,
            excedente,
            cuotas_pagadas,
            cuotas_totales: deuda.cuotas_totales,
        }
    }

    pub fn saldada(&self) -> bool {
        self.saldo_pendiente == 0 && self.monto_pagado >= self.monto_total
    }

    pub fn porcentaje_pagado(&self) -> f64 {
        if self.monto_total <= 0 {
            return 0.0;
        }
        (self.monto_pagado as f64 / self.monto_total as f64) * 100.0
    }

    /// Sugiere el importe de la próxima cuota distribuyendo el saldo pendiente
    /// entre las cuotas restantes, o el saldo pendiente completo si no tiene plazo fijo.
    pub fn monto_cuota_sugerido(&self) -> i64 {
        if self.saldo_pendiente <= 0 {
            return 0;
        }
        match self.cuotas_totales {
            Some(total) if total > 0 => {
                let restantes = i128::from(total.saturating_sub(self.cuotas_pagadas).max(1));
                let saldo = i128::from(self.saldo_pendiente);
                ((saldo + restantes - 1) / restantes) as i64
            }
            _ => self.saldo_pendiente,
        }
    }
}
