use std::cmp::Reverse;
use std::collections::HashMap;

use chrono::Datelike;

use crate::entidades::{
    ActividadMensual, Categoria, ClasificacionTransaccion, ComparacionMensual, Cuenta,
    DireccionFlujo, EstadoTransaccion, GastoPorCategoria, Moneda, Movimiento, NaiveDate,
    PeriodoMensual, ResumenFinanciero, SituacionActual, TipoCuenta,
};
use crate::errores::ErrorFinanzas;

pub struct ServicioResumen;

impl ServicioResumen {
    /// La fecha de hoy solo limita la comparativa del mes en curso. Los totales del
    /// período respetan el estado registrado, igual que el presupuesto mensual.
    pub fn calcular(
        periodo: PeriodoMensual,
        hoy: NaiveDate,
        moneda: Moneda,
        cuentas: &[Cuenta],
        categorias: &[Categoria],
        movimientos: &[Movimiento],
    ) -> Result<ResumenFinanciero, ErrorFinanzas> {
        let situacion = situacion_actual(cuentas, &moneda)?;
        let mut historico = [ActividadMensual::nueva(periodo); 6];
        for i in (1..historico.len()).rev() {
            historico[i - 1].periodo = historico[i].periodo.mes_anterior();
        }
        let mut comparacion = ComparacionMensual {
            hasta_dia: periodo.contiene_fecha(hoy).then(|| hoy.day()),
            seleccionado: ActividadMensual::nueva(periodo),
            anterior: ActividadMensual::nueva(periodo.mes_anterior()),
        };
        let categorias_salida: HashMap<_, _> = categorias
            .iter()
            .filter(|c| c.tipo == DireccionFlujo::Salida)
            .map(|c| (c.id, c))
            .collect();
        let mut gastos = HashMap::new();
        let mut por_cobrar = 0;
        let mut por_pagar = 0;

        for mov in movimientos {
            if mov.monto.moneda.codigo != moneda.codigo {
                continue;
            }
            let flujo = match mov.transaccion {
                ClasificacionTransaccion::Ingreso => DireccionFlujo::Entrada,
                ClasificacionTransaccion::Gasto => DireccionFlujo::Salida,
                ClasificacionTransaccion::Transferencia => continue,
            };
            let mes = PeriodoMensual::desde_fecha(mov.fecha);
            let monto = mov.monto.monto;
            if mov.estado == EstadoTransaccion::Pendiente {
                if mes == periodo {
                    match flujo {
                        DireccionFlujo::Entrada => acumular(&mut por_cobrar, monto)?,
                        DireccionFlujo::Salida => acumular(&mut por_pagar, monto)?,
                    }
                }
                continue;
            }

            let Some(actividad) = historico.iter_mut().find(|a| a.periodo == mes) else {
                continue;
            };
            sumar_actividad(actividad, &flujo, monto)?;
            if mes == periodo && flujo == DireccionFlujo::Salida {
                let id = mov
                    .categoria_id
                    .filter(|id| categorias_salida.contains_key(id));
                acumular(gastos.entry(id).or_default(), monto)?;
            }
            if comparacion
                .hasta_dia
                .is_none_or(|dia| mov.fecha.day() <= dia)
            {
                if mes == periodo {
                    sumar_actividad(&mut comparacion.seleccionado, &flujo, monto)?;
                } else if mes == comparacion.anterior.periodo {
                    sumar_actividad(&mut comparacion.anterior, &flujo, monto)?;
                }
            }
        }

        let mut gastos_por_categoria: Vec<_> = gastos
            .into_iter()
            .map(|(id, monto)| GastoPorCategoria {
                categoria: id.map(|id| categorias_salida[&id].clone()),
                monto,
            })
            .collect();
        gastos_por_categoria
            .sort_by_key(|g| (Reverse(g.monto), g.categoria.as_ref().map(|c| c.id)));

        let balance = historico[historico.len() - 1].balance();
        let balance_proyectado =
            importe(i128::from(balance) + i128::from(por_cobrar) - i128::from(por_pagar))?;
        Ok(ResumenFinanciero {
            moneda,
            situacion,
            historico,
            comparacion,
            por_cobrar,
            por_pagar,
            balance_proyectado,
            gastos_por_categoria,
        })
    }
}

fn situacion_actual(cuentas: &[Cuenta], moneda: &Moneda) -> Result<SituacionActual, ErrorFinanzas> {
    // Acumular con signo en i128 evita depender del orden al compensar activos y deudas.
    let (mut disponible, mut inversiones, mut deudas, mut patrimonio) = (0, 0, 0, 0);
    for cuenta in cuentas.iter().filter(|c| c.moneda.codigo == moneda.codigo) {
        let saldo = i128::from(cuenta.saldo);
        patrimonio += saldo;
        match cuenta.tipo {
            TipoCuenta::Efectivo | TipoCuenta::Banco => disponible += saldo,
            TipoCuenta::Inversion => inversiones += saldo,
            TipoCuenta::TarjetaCredito => deudas += (-saldo).max(0),
        }
    }
    Ok(SituacionActual {
        disponible: importe(disponible)?,
        inversiones: importe(inversiones)?,
        deudas: importe(deudas)?,
        patrimonio: importe(patrimonio)?,
    })
}

fn importe(valor: i128) -> Result<i64, ErrorFinanzas> {
    valor
        .try_into()
        .map_err(|_| ErrorFinanzas::DesbordamientoMonto)
}

fn sumar_actividad(
    actividad: &mut ActividadMensual,
    flujo: &DireccionFlujo,
    monto: i64,
) -> Result<(), ErrorFinanzas> {
    match flujo {
        DireccionFlujo::Entrada => acumular(&mut actividad.ingresos, monto),
        DireccionFlujo::Salida => acumular(&mut actividad.gastos, monto),
    }
}

fn acumular(total: &mut i64, monto: i64) -> Result<(), ErrorFinanzas> {
    if monto <= 0 {
        return Err(ErrorFinanzas::MontoInvalido(monto));
    }
    *total = total
        .checked_add(monto)
        .ok_or(ErrorFinanzas::DesbordamientoMonto)?;
    Ok(())
}
