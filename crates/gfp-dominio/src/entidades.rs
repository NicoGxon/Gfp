use std::fmt;

use chrono::Datelike;
pub use chrono::NaiveDate;

use crate::errores::ErrorFinanzas;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CuentaId(pub i64);

impl fmt::Display for CuentaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CategoriaId(pub i64);

impl fmt::Display for CategoriaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MovimientoId(pub i64);

impl fmt::Display for MovimientoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    pub id: CategoriaId,
    pub nombre: String,
    pub tipo: DireccionFlujo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaCategoria {
    pub nombre: String,
    pub tipo: DireccionFlujo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cuenta {
    pub id: CuentaId,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: Moneda,
    pub saldo: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaCuenta {
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: Moneda,
    pub saldo: i64,
}

impl Cuenta {
    pub fn validar_moneda(&self, moneda: &Moneda) -> Result<(), ErrorFinanzas> {
        if self.moneda.codigo != moneda.codigo {
            return Err(ErrorFinanzas::MonedaIncompatible {
                esperada: self.moneda.codigo.clone(),
                recibida: moneda.codigo.clone(),
            });
        }
        Ok(())
    }

    pub fn aplicar_flujo(
        &mut self,
        monto: &Dinero,
        tipo: &DireccionFlujo,
    ) -> Result<(), ErrorFinanzas> {
        if monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(monto.monto));
        }
        self.validar_moneda(&monto.moneda)?;

        match tipo {
            DireccionFlujo::Entrada => {
                self.saldo = self
                    .saldo
                    .checked_add(monto.monto)
                    .ok_or(ErrorFinanzas::DesbordamientoMonto)?;
            }
            DireccionFlujo::Salida => {
                if self.tipo != TipoCuenta::TarjetaCredito && self.saldo < monto.monto {
                    return Err(ErrorFinanzas::SaldoInsuficiente {
                        cuenta_id: self.id,
                        saldo_actual: self.saldo,
                        monto_requerido: monto.monto,
                    });
                }
                self.saldo = self
                    .saldo
                    .checked_sub(monto.monto)
                    .ok_or(ErrorFinanzas::DesbordamientoMonto)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dinero {
    pub monto: i64,
    pub moneda: Moneda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moneda {
    pub codigo: String,
    pub decimales: u8,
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
pub enum TipoCuenta {
    Efectivo,
    Banco,
    TarjetaCredito,
    Inversion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DireccionFlujo {
    Entrada,
    Salida,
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
        match flujo {
            DireccionFlujo::Salida => self.presupuestado.saturating_sub(self.real),
            DireccionFlujo::Entrada => self.real.saturating_sub(self.presupuestado),
        }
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
        match self.categoria.tipo {
            DireccionFlujo::Salida => self.presupuestado.saturating_sub(self.real),
            DireccionFlujo::Entrada => self.real.saturating_sub(self.presupuestado),
        }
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
        self.ingresos
            .presupuestado
            .saturating_sub(self.gastos.presupuestado)
    }

    pub fn balance_real(&self) -> i64 {
        self.ingresos.real.saturating_sub(self.gastos.real)
    }

    pub fn diferencia_balance(&self) -> i64 {
        self.balance_real()
            .saturating_sub(self.balance_presupuestado())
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
