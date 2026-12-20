use crate::aritmetica::diferencia_no_negativos;
use crate::errores::ErrorFinanzas;

use super::{Categoria, Moneda, PeriodoMensual, ResumenPresupuestoMensual};

/// Saldos de hoy, independientes del período seleccionado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SituacionActual {
    pub disponible: i64,
    pub inversiones: i64,
    /// Suma positiva de las deudas, sin compensar saldos a favor de otras tarjetas.
    pub deudas: i64,
    /// Incluye todas las cuentas con su signo, incluso las tarjetas con saldo a favor.
    pub patrimonio: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActividadMensual {
    pub periodo: PeriodoMensual,
    pub ingresos: i64,
    pub gastos: i64,
}

impl ActividadMensual {
    pub(crate) fn nueva(periodo: PeriodoMensual) -> Self {
        Self {
            periodo,
            ingresos: 0,
            gastos: 0,
        }
    }

    pub fn balance(&self) -> i64 {
        diferencia_no_negativos(self.ingresos, self.gastos)
    }

    /// Porcentaje de ingresos no gastados. Puede ser negativo si hay déficit.
    pub fn tasa_ahorro(&self) -> Option<f64> {
        (self.ingresos > 0).then(|| {
            let balance = i128::from(self.ingresos) - i128::from(self.gastos);
            balance as f64 / self.ingresos as f64 * 100.0
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComparacionMensual {
    /// Día de corte inclusivo para ambos meses; None compara meses completos.
    pub hasta_dia: Option<u32>,
    pub seleccionado: ActividadMensual,
    pub anterior: ActividadMensual,
}

impl ComparacionMensual {
    pub fn variacion_ingresos(&self) -> Option<f64> {
        variacion_porcentual(self.seleccionado.ingresos, self.anterior.ingresos)
    }

    pub fn variacion_gastos(&self) -> Option<f64> {
        variacion_porcentual(self.seleccionado.gastos, self.anterior.gastos)
    }

    pub fn variacion_balance(&self) -> Option<f64> {
        variacion_porcentual(self.seleccionado.balance(), self.anterior.balance())
    }
}

fn variacion_porcentual(actual: i64, anterior: i64) -> Option<f64> {
    // Reducir un déficit es una mejora, incluso si ambos balances son negativos.
    (anterior != 0).then(|| {
        let cambio = i128::from(actual) - i128::from(anterior);
        cambio as f64 / anterior.unsigned_abs() as f64 * 100.0
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoPorCategoria {
    /// None agrupa gastos sin categoría o sin una categoría de salida válida.
    pub categoria: Option<Categoria>,
    pub monto: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenFinanciero {
    pub moneda: Moneda,
    pub situacion: SituacionActual,
    /// Movimientos completados, del mes más antiguo al seleccionado, sin saltos.
    pub historico: [ActividadMensual; 6],
    pub comparacion: ComparacionMensual,
    pub por_cobrar: i64,
    pub por_pagar: i64,
    pub movimientos_pendientes: usize,
    pub balance_proyectado: i64,
    /// Gastos del mes seleccionado (sin filtrar por estado), de mayor a menor monto.
    pub gastos_por_categoria: Vec<GastoPorCategoria>,
}

impl ResumenFinanciero {
    pub fn actividad(&self) -> &ActividadMensual {
        &self.historico[self.historico.len() - 1]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenConPresupuesto {
    pub financiero: ResumenFinanciero,
    pub presupuesto: Result<ResumenPresupuestoMensual, ErrorFinanzas>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actividad(ingresos: i64, gastos: i64) -> ActividadMensual {
        ActividadMensual {
            periodo: PeriodoMensual::nuevo(2026, 3).unwrap(),
            ingresos,
            gastos,
        }
    }

    #[test]
    fn actividad_mensual_calcula_balance_y_tasa_ahorro() {
        let superavit = actividad(4_000, 2_800);
        assert_eq!(superavit.balance(), 1_200);
        assert_eq!(superavit.tasa_ahorro(), Some(30.0));

        let deficit = actividad(100, 150);
        assert_eq!(deficit.balance(), -50);
        assert_eq!(deficit.tasa_ahorro(), Some(-50.0));

        let sin_ingresos = actividad(0, i64::MAX);
        assert_eq!(sin_ingresos.balance(), i64::MIN + 1);
        assert_eq!(sin_ingresos.tasa_ahorro(), None);
    }

    #[test]
    fn comparacion_mensual_maneja_base_cero_y_mejora_de_deficit() {
        let sin_base = ComparacionMensual {
            hasta_dia: None,
            seleccionado: actividad(100, 50),
            anterior: actividad(0, 0),
        };
        assert_eq!(sin_base.variacion_ingresos(), None);
        assert_eq!(sin_base.variacion_gastos(), None);
        assert_eq!(sin_base.variacion_balance(), None);

        // Déficit de -200 a -100 es una mejora de +50%
        let mejora_deficit = ComparacionMensual {
            hasta_dia: Some(15),
            seleccionado: actividad(100, 200),
            anterior: actividad(0, 200),
        };
        assert_eq!(mejora_deficit.variacion_gastos(), Some(0.0));
        assert_eq!(mejora_deficit.variacion_balance(), Some(50.0));

        // Déficit de -100 a -150 es un empeoramiento de -50%
        let empeora_deficit = ComparacionMensual {
            hasta_dia: None,
            seleccionado: actividad(0, 150),
            anterior: actividad(0, 100),
        };
        assert_eq!(empeora_deficit.variacion_balance(), Some(-50.0));

        // Pasar de déficit -100 a superávit +100 es +200%
        let recuperacion = ComparacionMensual {
            hasta_dia: None,
            seleccionado: actividad(200, 100),
            anterior: actividad(0, 100),
        };
        assert_eq!(recuperacion.variacion_balance(), Some(200.0));
    }
}
