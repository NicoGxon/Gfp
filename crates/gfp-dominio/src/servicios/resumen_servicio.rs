use std::cmp::Reverse;
use std::collections::HashMap;

use crate::aritmetica::importe_desde_i128;
use crate::entidades::{
    Categoria, CategoriaId, Cuenta, DireccionFlujo, GastoPorCategoria, Moneda, Movimiento,
    NaiveDate, PeriodoMensual, Presupuesto, ResumenConPresupuesto, ResumenFinanciero,
    SituacionActual, TipoCuenta,
};
use crate::errores::ErrorFinanzas;
use crate::servicios::agregacion_mensual::{VentanaResumen, agregar_ventana_resumen};
use crate::servicios::presupuesto_servicio::ServicioPresupuestos;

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
        let ventana = agregar_ventana_resumen(periodo, hoy, &moneda.codigo, categorias, movimientos)?;
        construir_resumen_financiero(moneda, situacion, categorias, ventana)
    }

    /// Reutiliza el mismo agregado mensual para construir las cifras financieras y la
    /// comparativa presupuestaria en un solo recorrido sobre los movimientos.
    pub fn calcular_con_presupuesto(
        periodo: PeriodoMensual,
        hoy: NaiveDate,
        moneda: Moneda,
        cuentas: &[Cuenta],
        categorias: &[Categoria],
        presupuestos: &[Presupuesto],
        movimientos: &[Movimiento],
    ) -> Result<ResumenConPresupuesto, ErrorFinanzas> {
        let situacion = situacion_actual(cuentas, &moneda)?;
        let ventana = agregar_ventana_resumen(periodo, hoy, &moneda.codigo, categorias, movimientos)?;
        let presupuesto = ServicioPresupuestos::construir_resumen_mensual(
            moneda.clone(),
            categorias,
            presupuestos,
            &ventana.mes,
        );
        let financiero = construir_resumen_financiero(moneda, situacion, categorias, ventana)?;
        Ok(ResumenConPresupuesto {
            financiero,
            presupuesto,
        })
    }
}

fn construir_resumen_financiero(
    moneda: Moneda,
    situacion: SituacionActual,
    categorias: &[Categoria],
    ventana: VentanaResumen,
) -> Result<ResumenFinanciero, ErrorFinanzas> {
    let categorias_salida: HashMap<CategoriaId, &Categoria> = categorias
        .iter()
        .filter(|c| c.tipo == DireccionFlujo::Salida)
        .map(|c| (c.id, c))
        .collect();
    let mut gastos_por_categoria: Vec<GastoPorCategoria> = ventana
        .mes
        .gastos_totales_por_categoria
        .iter()
        .filter_map(|(id, &monto)| {
            categorias_salida.get(id).map(|cat| GastoPorCategoria {
                categoria: Some((*cat).clone()),
                monto,
            })
        })
        .collect();
    if ventana.mes.gastos_totales_sin_categoria > 0 {
        gastos_por_categoria.push(GastoPorCategoria {
            categoria: None,
            monto: ventana.mes.gastos_totales_sin_categoria,
        });
    }
    gastos_por_categoria.sort_by_key(|g| (Reverse(g.monto), g.categoria.as_ref().map(|c| c.id)));

    let pendientes = ventana.mes.pendientes;
    let balance_proyectado = importe_desde_i128(
        i128::from(ventana.mes.ingresos_completados) - i128::from(ventana.mes.gastos_completados)
            + i128::from(pendientes.por_cobrar)
            - i128::from(pendientes.por_pagar),
    )?;
    Ok(ResumenFinanciero {
        moneda,
        situacion,
        historico: ventana.historico,
        comparacion: ventana.comparacion,
        por_cobrar: pendientes.por_cobrar,
        por_pagar: pendientes.por_pagar,
        movimientos_pendientes: pendientes.cantidad,
        balance_proyectado,
        gastos_por_categoria,
    })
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
        disponible: importe_desde_i128(disponible)?,
        inversiones: importe_desde_i128(inversiones)?,
        deudas: importe_desde_i128(deudas)?,
        patrimonio: importe_desde_i128(patrimonio)?,
    })
}
