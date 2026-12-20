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

#[cfg(test)]
mod tests {
    use super::*;

    fn partida(
        id: Option<i64>,
        tipo: DireccionFlujo,
        presupuestado: i64,
        real: i64,
    ) -> EstadoPartidaPresupuesto {
        EstadoPartidaPresupuesto {
            presupuesto_id: id.map(PresupuestoId),
            categoria: Categoria {
                id: CategoriaId(1),
                nombre: "Cat".into(),
                tipo,
            },
            presupuestado,
            real,
        }
    }

    #[test]
    fn periodo_mensual_valida_navega_y_suma_meses() {
        assert_eq!(
            PeriodoMensual::nuevo(2026, 0),
            Err(ErrorFinanzas::PeriodoInvalido { anio: 2026, mes: 0 })
        );
        assert_eq!(
            PeriodoMensual::nuevo(2026, 13),
            Err(ErrorFinanzas::PeriodoInvalido { anio: 2026, mes: 13 })
        );

        let enero = PeriodoMensual::nuevo(2026, 1).unwrap();
        assert_eq!(enero.anio(), 2026);
        assert_eq!(enero.mes(), 1);
        assert_eq!(enero.to_string(), "2026-01");
        assert_eq!(enero.mes_anterior(), PeriodoMensual::nuevo(2025, 12).unwrap());
        assert_eq!(enero.mes_siguiente(), PeriodoMensual::nuevo(2026, 2).unwrap());

        let diciembre = PeriodoMensual::nuevo(2026, 12).unwrap();
        assert_eq!(diciembre.mes_siguiente(), PeriodoMensual::nuevo(2027, 1).unwrap());
        assert_eq!(diciembre.sumar_meses(0), diciembre);
        assert_eq!(diciembre.sumar_meses(1), PeriodoMensual::nuevo(2027, 1).unwrap());
        assert_eq!(enero.sumar_meses(12), PeriodoMensual::nuevo(2027, 1).unwrap());
        assert_eq!(enero.sumar_meses(25), PeriodoMensual::nuevo(2028, 2).unwrap());

        let fecha_dic = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let fecha_nov = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        assert_eq!(PeriodoMensual::desde_fecha(fecha_dic), diciembre);
        assert!(diciembre.contiene_fecha(fecha_dic));
        assert!(!diciembre.contiene_fecha(fecha_nov));
        assert!(enero < diciembre);
    }

    #[test]
    fn estado_ejecucion_respeta_umbrales_de_gasto_e_ingreso() {
        // Sin presupuesto
        let sin_pres = partida(None, DireccionFlujo::Salida, 0, 500);
        assert!(!sin_pres.tiene_presupuesto());
        assert_eq!(sin_pres.porcentaje_ejecucion(), None);
        assert_eq!(sin_pres.estado(), EstadoEjecucionPresupuesto::SinPresupuesto);
        assert!(!sin_pres.excedido());

        // Gasto: <85% EnRango, >=85% y <=100% Atencion, >100% Excedido
        let bajo_85 = partida(Some(1), DireccionFlujo::Salida, 1_000, 849);
        assert_eq!(bajo_85.estado(), EstadoEjecucionPresupuesto::EnRango);
        assert!(!bajo_85.excedido());

        let exacto_85 = partida(Some(1), DireccionFlujo::Salida, 1_000, 850);
        assert_eq!(exacto_85.estado(), EstadoEjecucionPresupuesto::Atencion);

        let exacto_100 = partida(Some(1), DireccionFlujo::Salida, 1_000, 1_000);
        assert_eq!(exacto_100.estado(), EstadoEjecucionPresupuesto::Atencion);
        assert!(!exacto_100.excedido());

        let excedido = partida(Some(1), DireccionFlujo::Salida, 1_000, 1_001);
        assert_eq!(excedido.estado(), EstadoEjecucionPresupuesto::Excedido);
        assert!(excedido.excedido());

        // Ingreso: <100% Atencion, >=100% EnRango
        let ing_bajo = partida(Some(2), DireccionFlujo::Entrada, 1_000, 999);
        assert_eq!(ing_bajo.estado(), EstadoEjecucionPresupuesto::Atencion);

        let ing_exacto = partida(Some(2), DireccionFlujo::Entrada, 1_000, 1_000);
        assert_eq!(ing_exacto.estado(), EstadoEjecucionPresupuesto::EnRango);
    }

    #[test]
    fn diferencia_y_porcentaje_respetan_signo_semantico_por_flujo() {
        let totales_gasto = TotalesFlujoPresupuesto {
            presupuestado: 25_000,
            real: 45_000,
            sin_categoria: 0,
        };
        assert_eq!(totales_gasto.diferencia(&DireccionFlujo::Salida), -20_000);
        assert_eq!(totales_gasto.porcentaje_ejecucion(), Some(180.0));
        assert_eq!(
            totales_gasto.estado(&DireccionFlujo::Salida),
            EstadoEjecucionPresupuesto::Excedido
        );

        let totales_ingreso = TotalesFlujoPresupuesto {
            presupuestado: 100_000,
            real: 120_000,
            sin_categoria: 0,
        };
        assert_eq!(totales_ingreso.diferencia(&DireccionFlujo::Entrada), 20_000);
        assert_eq!(totales_ingreso.porcentaje_ejecucion(), Some(120.0));

        let sin_meta = TotalesFlujoPresupuesto {
            presupuestado: 0,
            real: 10_000,
            sin_categoria: 0,
        };
        assert_eq!(sin_meta.porcentaje_ejecucion(), None);
        assert_eq!(
            sin_meta.estado(&DireccionFlujo::Entrada),
            EstadoEjecucionPresupuesto::SinPresupuesto
        );
    }

    #[test]
    fn resumen_presupuesto_calcula_balances_fronteras_y_filtra_por_flujo() {
        let resumen = ResumenPresupuestoMensual {
            periodo: PeriodoMensual::nuevo(2026, 3).unwrap(),
            moneda: Moneda {
                codigo: "COP".into(),
                decimales: 0,
            },
            ingresos: TotalesFlujoPresupuesto {
                presupuestado: 1,
                real: 0,
                sin_categoria: 0,
            },
            gastos: TotalesFlujoPresupuesto {
                presupuestado: 0,
                real: i64::MAX,
                sin_categoria: 0,
            },
            partidas: vec![
                partida(Some(1), DireccionFlujo::Entrada, 1, 0),
                partida(None, DireccionFlujo::Salida, 0, i64::MAX),
            ],
            movimientos_pendientes_excluidos: 0,
        };

        assert_eq!(resumen.balance_presupuestado(), 1);
        assert_eq!(resumen.balance_real(), -i64::MAX);
        assert_eq!(resumen.diferencia_balance(), Ok(i64::MIN));
        assert!(resumen.tiene_presupuestos());
        assert_eq!(resumen.partidas_por_flujo(&DireccionFlujo::Entrada).len(), 1);
        assert_eq!(resumen.partidas_por_flujo(&DireccionFlujo::Salida).len(), 1);

        let mut desbordado = resumen;
        desbordado.ingresos.presupuestado = 2;
        assert_eq!(
            desbordado.diferencia_balance(),
            Err(ErrorFinanzas::DesbordamientoMonto)
        );
        desbordado.partidas.retain(|p| !p.tiene_presupuesto());
        assert!(!desbordado.tiene_presupuestos());
    }
}
