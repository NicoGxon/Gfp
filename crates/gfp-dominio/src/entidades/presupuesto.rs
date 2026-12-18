use std::fmt;

use chrono::{Datelike, NaiveDate};

use crate::aritmetica::{diferencia_no_negativos, importe_desde_i128};
use crate::errores::ErrorFinanzas;

use super::{Categoria, CategoriaId, Dinero, DireccionFlujo, Moneda};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PresupuestoId(pub i64);

impl fmt::Display for PresupuestoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PeriodoMensual {
    anio: i32,
    mes: u8,
}

impl PeriodoMensual {
    pub fn nuevo(anio: i32, mes: u8) -> Result<Self, ErrorFinanzas> {
        if !(1..=12).contains(&mes) {
            return Err(ErrorFinanzas::PeriodoInvalido { anio, mes });
        }
        Ok(Self { anio, mes })
    }

    pub fn desde_fecha(fecha: NaiveDate) -> Self {
        Self {
            anio: fecha.year(),
            mes: fecha.month() as u8,
        }
    }

    pub fn anio(self) -> i32 {
        self.anio
    }

    pub fn mes(self) -> u8 {
        self.mes
    }

    pub fn mes_anterior(self) -> Self {
        if self.mes == 1 {
            Self {
                anio: self.anio - 1,
                mes: 12,
            }
        } else {
            Self {
                anio: self.anio,
                mes: self.mes - 1,
            }
        }
    }

    pub fn mes_siguiente(self) -> Self {
        if self.mes == 12 {
            Self {
                anio: self.anio + 1,
                mes: 1,
            }
        } else {
            Self {
                anio: self.anio,
                mes: self.mes + 1,
            }
        }
    }

    pub fn sumar_meses(self, meses: u32) -> Self {
        let total = i64::from(self.anio) * 12 + i64::from(self.mes - 1) + i64::from(meses);
        let anio = total.div_euclid(12) as i32;
        let mes = (total.rem_euclid(12) + 1) as u8;
        Self { anio, mes }
    }

    pub fn contiene_fecha(self, fecha: NaiveDate) -> bool {
        fecha.year() == self.anio && fecha.month() as u8 == self.mes
    }
}

impl fmt::Display for PeriodoMensual {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.anio, self.mes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presupuesto {
    pub id: PresupuestoId,
    pub periodo: PeriodoMensual,
    pub categoria_id: CategoriaId,
    pub monto: Dinero,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevoPresupuesto {
    pub periodo: PeriodoMensual,
    pub categoria_id: CategoriaId,
    pub monto: Dinero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoEjecucionPresupuesto {
    SinPresupuesto,
    EnRango,
    Atencion,
    Excedido,
}

fn calcular_diferencia(flujo: &DireccionFlujo, presupuestado: i64, real: i64) -> i64 {
    match flujo {
        DireccionFlujo::Salida => diferencia_no_negativos(presupuestado, real),
        DireccionFlujo::Entrada => diferencia_no_negativos(real, presupuestado),
    }
}

fn calcular_porcentaje(presupuestado: i64, real: i64) -> Option<f64> {
    if presupuestado <= 0 {
        return None;
    }
    Some((real as f64 / presupuestado as f64) * 100.0)
}

fn calcular_estado_ejecucion(
    flujo: &DireccionFlujo,
    presupuestado: i64,
    real: i64,
) -> EstadoEjecucionPresupuesto {
    if presupuestado <= 0 {
        return EstadoEjecucionPresupuesto::SinPresupuesto;
    }
    match flujo {
        DireccionFlujo::Salida => {
            if real > presupuestado {
                EstadoEjecucionPresupuesto::Excedido
            } else if i128::from(real) * 100 >= i128::from(presupuestado) * 85 {
                EstadoEjecucionPresupuesto::Atencion
            } else {
                EstadoEjecucionPresupuesto::EnRango
            }
        }
        DireccionFlujo::Entrada => {
            if real >= presupuestado {
                EstadoEjecucionPresupuesto::EnRango
            } else {
                EstadoEjecucionPresupuesto::Atencion
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TotalesFlujoPresupuesto {
    pub presupuestado: i64,
    pub real: i64,
    pub sin_categoria: i64,
}

impl TotalesFlujoPresupuesto {
    /// Diferencia con signo semántico: positiva cuando es favorable
    /// (disponible en gastos o superávit en ingresos), negativa cuando es desfavorable.
    pub fn diferencia(&self, flujo: &DireccionFlujo) -> i64 {
        calcular_diferencia(flujo, self.presupuestado, self.real)
    }

    pub fn porcentaje_ejecucion(&self) -> Option<f64> {
        calcular_porcentaje(self.presupuestado, self.real)
    }

    pub fn estado(&self, flujo: &DireccionFlujo) -> EstadoEjecucionPresupuesto {
        calcular_estado_ejecucion(flujo, self.presupuestado, self.real)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoPartidaPresupuesto {
    pub presupuesto_id: Option<PresupuestoId>,
    pub categoria: Categoria,
    pub presupuestado: i64,
    pub real: i64,
}

impl EstadoPartidaPresupuesto {
    pub fn tiene_presupuesto(&self) -> bool {
        self.presupuesto_id.is_some()
    }

    /// Diferencia con signo semántico: positiva cuando es favorable
    /// (disponible en gastos o superávit en ingresos), negativa cuando es desfavorable.
    pub fn diferencia(&self) -> i64 {
        calcular_diferencia(&self.categoria.tipo, self.presupuestado, self.real)
    }

    pub fn porcentaje_ejecucion(&self) -> Option<f64> {
        calcular_porcentaje(self.presupuestado, self.real)
    }

    pub fn estado(&self) -> EstadoEjecucionPresupuesto {
        calcular_estado_ejecucion(&self.categoria.tipo, self.presupuestado, self.real)
    }

    pub fn excedido(&self) -> bool {
        self.estado() == EstadoEjecucionPresupuesto::Excedido
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenPresupuestoMensual {
    pub periodo: PeriodoMensual,
    pub moneda: Moneda,
    pub ingresos: TotalesFlujoPresupuesto,
    pub gastos: TotalesFlujoPresupuesto,
    pub partidas: Vec<EstadoPartidaPresupuesto>,
    pub movimientos_pendientes_excluidos: usize,
}

impl ResumenPresupuestoMensual {
    pub fn balance_presupuestado(&self) -> i64 {
        diferencia_no_negativos(self.ingresos.presupuestado, self.gastos.presupuestado)
    }

    pub fn balance_real(&self) -> i64 {
        diferencia_no_negativos(self.ingresos.real, self.gastos.real)
    }

    pub fn diferencia_balance(&self) -> Result<i64, ErrorFinanzas> {
        let real = i128::from(self.ingresos.real) - i128::from(self.gastos.real);
        let presupuestado =
            i128::from(self.ingresos.presupuestado) - i128::from(self.gastos.presupuestado);
        importe_desde_i128(real - presupuestado)
    }

    pub fn tiene_presupuestos(&self) -> bool {
        self.partidas.iter().any(|p| p.tiene_presupuesto())
    }

    pub fn partidas_por_flujo(&self, flujo: &DireccionFlujo) -> Vec<&EstadoPartidaPresupuesto> {
        self.partidas
            .iter()
            .filter(|p| p.categoria.tipo == *flujo)
            .collect()
    }
}
