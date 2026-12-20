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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entidades::Moneda;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn deuda_base(monto: i64, cuotas_totales: Option<u16>) -> Movimiento {
        Movimiento {
            id: MovimientoId(10),
            fecha: fecha(2026, 1, 15),
            monto: Dinero {
                monto,
                moneda: Moneda {
                    codigo: "COP".into(),
                    decimales: 0,
                },
            },
            cuenta_id: CuentaId(4),
            categoria_id: None,
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Laptop".into(),
            estado: EstadoTransaccion::Pendiente,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales,
        }
    }

    fn pago_de(id: i64, deuda_id: Option<MovimientoId>, monto: i64, estado: EstadoTransaccion) -> Movimiento {
        Movimiento {
            id: MovimientoId(id),
            transaccion: ClasificacionTransaccion::Transferencia,
            tipo: DireccionFlujo::Entrada,
            estado,
            deuda_id,
            cuotas_totales: None,
            ..deuda_base(monto, None)
        }
    }

    #[test]
    fn periodos_de_cuotas_y_vigencia_como_pendiente() {
        // Sin cuotas o con 0 cuotas: vigente solo en el mes de compra
        for cuotas in [None, Some(0)] {
            let sin_cuotas = deuda_base(100, cuotas);
            assert_eq!(sin_cuotas.periodo_inicio_cuotas(), None);
            assert_eq!(
                sin_cuotas.periodo_fin_estipulado(),
                PeriodoMensual::nuevo(2026, 1).unwrap()
            );
            assert!(sin_cuotas.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, 1).unwrap()));
            assert!(!sin_cuotas.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, 2).unwrap()));
        }

        // Compra en enero a 3 cuotas -> inicio feb, fin abr, vigente ene..abr
        let a_3 = deuda_base(300_000, Some(3));
        assert_eq!(
            a_3.periodo_inicio_cuotas(),
            Some(PeriodoMensual::nuevo(2026, 2).unwrap())
        );
        assert_eq!(
            a_3.periodo_fin_estipulado(),
            PeriodoMensual::nuevo(2026, 4).unwrap()
        );
        assert!(!a_3.vigente_como_pendiente_en(PeriodoMensual::nuevo(2025, 12).unwrap()));
        for mes in 1..=4 {
            assert!(a_3.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, mes).unwrap()));
        }
        assert!(!a_3.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, 5).unwrap()));

        // Completados o transferencias nunca son vigentes como pendientes
        let completado = Movimiento {
            estado: EstadoTransaccion::Completado,
            ..a_3.clone()
        };
        assert!(!completado.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, 1).unwrap()));

        let transferencia = Movimiento {
            transaccion: ClasificacionTransaccion::Transferencia,
            ..a_3
        };
        assert!(!transferencia.vigente_como_pendiente_en(PeriodoMensual::nuevo(2026, 1).unwrap()));
    }

    #[test]
    fn es_deuda_pendiente_elegible_exige_gasto_salida_pendiente_sin_padre() {
        let base = deuda_base(50_000, Some(2));
        assert!(base.es_deuda_pendiente_elegible());

        assert!(!Movimiento {
            transaccion: ClasificacionTransaccion::Ingreso,
            ..base.clone()
        }
        .es_deuda_pendiente_elegible());
        assert!(!Movimiento {
            tipo: DireccionFlujo::Entrada,
            ..base.clone()
        }
        .es_deuda_pendiente_elegible());
        assert!(!Movimiento {
            estado: EstadoTransaccion::Completado,
            ..base.clone()
        }
        .es_deuda_pendiente_elegible());
        assert!(!Movimiento {
            deuda_id: Some(MovimientoId(1)),
            ..base
        }
        .es_deuda_pendiente_elegible());
    }

    #[test]
    fn progreso_deuda_calcula_saldo_excedente_porcentaje_y_filtra_pagos() {
        let deuda = deuda_base(100_000, Some(4));
        let pagos = [
            pago_de(1, Some(deuda.id), 25_000, EstadoTransaccion::Completado),
            pago_de(2, Some(deuda.id), 99_000, EstadoTransaccion::Pendiente), // ignorado
            pago_de(3, Some(MovimientoId(99)), 50_000, EstadoTransaccion::Completado), // otra deuda
        ];

        let parcial = ProgresoDeuda::calcular(&deuda, &pagos);
        assert_eq!(parcial.monto_pagado, 25_000);
        assert_eq!(parcial.saldo_pendiente, 75_000);
        assert_eq!(parcial.excedente, 0);
        assert_eq!(parcial.cuotas_pagadas, 1);
        assert!(!parcial.saldada());
        assert_eq!(parcial.porcentaje_pagado(), 25.0);

        // Sobrepago liquida y reporta excedente
        let pagos_excedidos = [
            pago_de(1, Some(deuda.id), 60_000, EstadoTransaccion::Completado),
            pago_de(2, Some(deuda.id), 60_000, EstadoTransaccion::Completado),
        ];
        let sobrepago = ProgresoDeuda::calcular(&deuda, &pagos_excedidos);
        assert_eq!(sobrepago.monto_pagado, 120_000);
        assert_eq!(sobrepago.saldo_pendiente, 0);
        assert_eq!(sobrepago.excedente, 20_000);
        assert!(sobrepago.saldada());
        assert_eq!(sobrepago.porcentaje_pagado(), 120.0);

        // Deuda con monto <= 0 no produce NaN/Inf
        let invalida = ProgresoDeuda::calcular(&deuda_base(0, None), &[]);
        assert_eq!(invalida.porcentaje_pagado(), 0.0);
    }

    #[test]
    fn monto_cuota_sugerido_redondea_hacia_arriba_y_maneja_limites() {
        // 100 en 3 cuotas -> ceil(100 / 3) = 34
        let inexacta = ProgresoDeuda::calcular(&deuda_base(100, Some(3)), &[]);
        assert_eq!(inexacta.monto_cuota_sugerido(), 34);

        // Si ya se hicieron tantas o más cuotas que el plazo, sugiere todo el saldo restante
        let deuda = deuda_base(100, Some(2));
        let dos_abonos = [
            pago_de(1, Some(deuda.id), 20, EstadoTransaccion::Completado),
            pago_de(2, Some(deuda.id), 20, EstadoTransaccion::Completado),
        ];
        let vencida = ProgresoDeuda::calcular(&deuda, &dos_abonos);
        assert_eq!(vencida.saldo_pendiente, 60);
        assert_eq!(vencida.monto_cuota_sugerido(), 60);

        // Sin cuotas fijas: sugiere el saldo pendiente completo
        let libre = ProgresoDeuda::calcular(&deuda_base(80, None), &[]);
        assert_eq!(libre.monto_cuota_sugerido(), 80);

        // Deuda saldada: 0
        let saldada = ProgresoDeuda::calcular(
            &deuda,
            &[pago_de(1, Some(deuda.id), 100, EstadoTransaccion::Completado)],
        );
        assert_eq!(saldada.monto_cuota_sugerido(), 0);
    }
}
