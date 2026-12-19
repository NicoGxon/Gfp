use std::collections::HashMap;

use chrono::Datelike;

use crate::aritmetica::acumular_positivo;
use crate::entidades::{
    ActividadMensual, Categoria, CategoriaId, ClasificacionTransaccion, ComparacionMensual,
    DireccionFlujo, EstadoTransaccion, Movimiento, MovimientoId, NaiveDate, PeriodoMensual,
};
use crate::errores::ErrorFinanzas;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendientesMensuales {
    pub(crate) por_cobrar: i64,
    pub(crate) por_pagar: i64,
    pub(crate) cantidad: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgregacionMensual {
    pub(crate) periodo: PeriodoMensual,
    pub(crate) ingresos_completados: i64,
    pub(crate) gastos_completados: i64,
    pub(crate) ingresos_sin_categoria: i64,
    pub(crate) gastos_sin_categoria: i64,
    pub(crate) reales_por_categoria: HashMap<CategoriaId, i64>,
    pub(crate) gastos_totales_por_categoria: HashMap<CategoriaId, i64>,
    pub(crate) gastos_totales_sin_categoria: i64,
    pub(crate) pendientes: PendientesMensuales,
}

impl AgregacionMensual {
    fn nuevo(periodo: PeriodoMensual) -> Self {
        Self {
            periodo,
            ingresos_completados: 0,
            gastos_completados: 0,
            ingresos_sin_categoria: 0,
            gastos_sin_categoria: 0,
            reales_por_categoria: HashMap::new(),
            gastos_totales_por_categoria: HashMap::new(),
            gastos_totales_sin_categoria: 0,
            pendientes: PendientesMensuales::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VentanaResumen {
    pub(crate) historico: [ActividadMensual; 6],
    pub(crate) comparacion: ComparacionMensual,
    pub(crate) mes: AgregacionMensual,
}

/// Agrega únicamente el período solicitado (usado por Presupuesto sin calcular histórico ni saldos).
pub(crate) fn agregar_mes(
    periodo: PeriodoMensual,
    codigo_moneda: &str,
    categorias: &[Categoria],
    movimientos: &[Movimiento],
) -> Result<AgregacionMensual, ErrorFinanzas> {
    let categorias_por_id: HashMap<CategoriaId, &Categoria> =
        categorias.iter().map(|c| (c.id, c)).collect();
    let pagados_por_deuda = sumar_pagos_por_deuda(movimientos, codigo_moneda);
    let mut mes = AgregacionMensual::nuevo(periodo);

    for mov in movimientos {
        if mov.monto.moneda.codigo == codigo_moneda
            && mov.transaccion == ClasificacionTransaccion::Gasto
            && periodo.contiene_fecha(mov.fecha)
        {
            acumular_gasto_en_mes(&mut mes, mov, &categorias_por_id)?;
        }
        let Some(flujo) =
            preparar_movimiento_actividad(&mut mes, mov, codigo_moneda, &pagados_por_deuda)?
        else {
            continue;
        };
        if !periodo.contiene_fecha(mov.fecha) {
            continue;
        }
        acumular_completado_en_mes(&mut mes, mov, &flujo, &categorias_por_id)?;
    }

    Ok(mes)
}

/// Agrega en un único recorrido el histórico de seis meses, los dos períodos comparables
/// (respetando el día de corte del mes en curso) y el desglose completo del período elegido.
pub(crate) fn agregar_ventana_resumen(
    periodo: PeriodoMensual,
    hoy: NaiveDate,
    codigo_moneda: &str,
    categorias: &[Categoria],
    movimientos: &[Movimiento],
) -> Result<VentanaResumen, ErrorFinanzas> {
    let mut historico = [ActividadMensual::nueva(periodo); 6];
    for i in (1..historico.len()).rev() {
        historico[i - 1].periodo = historico[i].periodo.mes_anterior();
    }
    let mut comparacion = ComparacionMensual {
        hasta_dia: periodo.contiene_fecha(hoy).then(|| hoy.day()),
        seleccionado: ActividadMensual::nueva(periodo),
        anterior: ActividadMensual::nueva(periodo.mes_anterior()),
    };
    let categorias_por_id: HashMap<CategoriaId, &Categoria> =
        categorias.iter().map(|c| (c.id, c)).collect();
    let pagados_por_deuda = sumar_pagos_por_deuda(movimientos, codigo_moneda);
    let mut mes = AgregacionMensual::nuevo(periodo);

    for mov in movimientos {
        if mov.monto.moneda.codigo == codigo_moneda
            && mov.transaccion == ClasificacionTransaccion::Gasto
            && periodo.contiene_fecha(mov.fecha)
        {
            acumular_gasto_en_mes(&mut mes, mov, &categorias_por_id)?;
        }
        let Some(flujo) =
            preparar_movimiento_actividad(&mut mes, mov, codigo_moneda, &pagados_por_deuda)?
        else {
            continue;
        };
        let periodo_mov = PeriodoMensual::desde_fecha(mov.fecha);
        let Some(idx) = indice_en_ventana(periodo, periodo_mov) else {
            continue;
        };
        if idx == 5 {
            acumular_completado_en_mes(&mut mes, mov, &flujo, &categorias_por_id)?;
            if comparacion
                .hasta_dia
                .is_none_or(|dia| mov.fecha.day() <= dia)
            {
                sumar_actividad(&mut comparacion.seleccionado, &flujo, mov.monto.monto)?;
            }
            continue;
        }
        sumar_actividad(&mut historico[idx], &flujo, mov.monto.monto)?;
        if idx == 4
            && comparacion
                .hasta_dia
                .is_none_or(|dia| mov.fecha.day() <= dia)
        {
            sumar_actividad(&mut comparacion.anterior, &flujo, mov.monto.monto)?;
        }
    }

    historico[5].ingresos = mes.ingresos_completados;
    historico[5].gastos = mes.gastos_completados;

    Ok(VentanaResumen {
        historico,
        comparacion,
        mes,
    })
}

/// Filtra por moneda y tipo de actividad; acumula pendientes vigentes en `mes` y
/// devuelve `Some(flujo)` únicamente para los movimientos completados.
fn preparar_movimiento_actividad(
    mes: &mut AgregacionMensual,
    mov: &Movimiento,
    codigo_moneda: &str,
    pagados_por_deuda: &HashMap<MovimientoId, i128>,
) -> Result<Option<DireccionFlujo>, ErrorFinanzas> {
    if mov.monto.moneda.codigo != codigo_moneda {
        return Ok(None);
    }
    let Some(flujo) = flujo_actividad(&mov.transaccion) else {
        return Ok(None);
    };
    if mov.estado != EstadoTransaccion::Completado {
        if mov.vigente_como_pendiente_en(mes.periodo) {
            acumular_pendiente(&mut mes.pendientes, mov, &flujo, pagados_por_deuda)?;
        }
        return Ok(None);
    }
    Ok(Some(flujo))
}

fn sumar_pagos_por_deuda(
    movimientos: &[Movimiento],
    codigo_moneda: &str,
) -> HashMap<MovimientoId, i128> {
    let mut pagados: HashMap<MovimientoId, i128> = HashMap::new();
    for mov in movimientos {
        if mov.estado == EstadoTransaccion::Completado
            && mov.monto.moneda.codigo == codigo_moneda
            && let Some(deuda_id) = mov.deuda_id
        {
            *pagados.entry(deuda_id).or_insert(0) += i128::from(mov.monto.monto.max(0));
        }
    }
    pagados
}

fn flujo_actividad(transaccion: &ClasificacionTransaccion) -> Option<DireccionFlujo> {
    match transaccion {
        ClasificacionTransaccion::Ingreso => Some(DireccionFlujo::Entrada),
        ClasificacionTransaccion::Gasto => Some(DireccionFlujo::Salida),
        ClasificacionTransaccion::Transferencia => None,
    }
}

fn indice_en_ventana(periodo_fin: PeriodoMensual, mes: PeriodoMensual) -> Option<usize> {
    let fin = i64::from(periodo_fin.anio()) * 12 + i64::from(periodo_fin.mes());
    let actual = i64::from(mes.anio()) * 12 + i64::from(mes.mes());
    let retroceso = fin - actual;
    (0..6).contains(&retroceso).then(|| 5 - retroceso as usize)
}

fn acumular_pendiente(
    pendientes: &mut PendientesMensuales,
    mov: &Movimiento,
    flujo: &DireccionFlujo,
    pagados_por_deuda: &HashMap<MovimientoId, i128>,
) -> Result<(), ErrorFinanzas> {
    if mov.monto.monto <= 0 {
        return Err(ErrorFinanzas::MontoInvalido(mov.monto.monto));
    }
    let pagado = pagados_por_deuda.get(&mov.id).copied().unwrap_or(0);
    let monto_restante = (i128::from(mov.monto.monto) - pagado).max(0) as i64;
    if monto_restante == 0 {
        return Ok(());
    }
    match flujo {
        DireccionFlujo::Entrada => acumular_positivo(&mut pendientes.por_cobrar, monto_restante)?,
        DireccionFlujo::Salida => acumular_positivo(&mut pendientes.por_pagar, monto_restante)?,
    }
    pendientes.cantidad += 1;
    Ok(())
}

fn acumular_completado_en_mes(
    mes: &mut AgregacionMensual,
    mov: &Movimiento,
    flujo: &DireccionFlujo,
    categorias_por_id: &HashMap<CategoriaId, &Categoria>,
) -> Result<(), ErrorFinanzas> {
    let monto = mov.monto.monto;
    match flujo {
        DireccionFlujo::Entrada => acumular_positivo(&mut mes.ingresos_completados, monto)?,
        DireccionFlujo::Salida => acumular_positivo(&mut mes.gastos_completados, monto)?,
    }

    match mov.categoria_id {
        Some(cat_id)
            if categorias_por_id
                .get(&cat_id)
                .is_some_and(|c| c.tipo == *flujo) =>
        {
            acumular_positivo(mes.reales_por_categoria.entry(cat_id).or_insert(0), monto)?;
        }
        _ => match flujo {
            DireccionFlujo::Entrada => acumular_positivo(&mut mes.ingresos_sin_categoria, monto)?,
            DireccionFlujo::Salida => acumular_positivo(&mut mes.gastos_sin_categoria, monto)?,
        },
    }

    Ok(())
}

fn acumular_gasto_en_mes(
    mes: &mut AgregacionMensual,
    mov: &Movimiento,
    categorias_por_id: &HashMap<CategoriaId, &Categoria>,
) -> Result<(), ErrorFinanzas> {
    let monto = mov.monto.monto;
    match mov.categoria_id {
        Some(cat_id)
            if categorias_por_id
                .get(&cat_id)
                .is_some_and(|c| c.tipo == DireccionFlujo::Salida) =>
        {
            acumular_positivo(
                mes.gastos_totales_por_categoria.entry(cat_id).or_insert(0),
                monto,
            )?;
        }
        _ => acumular_positivo(&mut mes.gastos_totales_sin_categoria, monto)?,
    }
    Ok(())
}

fn sumar_actividad(
    actividad: &mut ActividadMensual,
    flujo: &DireccionFlujo,
    monto: i64,
) -> Result<(), ErrorFinanzas> {
    match flujo {
        DireccionFlujo::Entrada => acumular_positivo(&mut actividad.ingresos, monto),
        DireccionFlujo::Salida => acumular_positivo(&mut actividad.gastos, monto),
    }
}
