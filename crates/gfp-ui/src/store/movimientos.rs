use std::borrow::Cow;
use std::collections::HashSet;

use gfp_dominio::entidades::{
    ClasificacionTransaccion, CuentaId, DireccionFlujo, EstadoTransaccion, Movimiento,
    MovimientoId, PeriodoMensual, ProgresoDeuda, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};
use gfp_dominio::servicios::transferencia_servicio::{
    ServicioTransferencias, SolicitudTransferencia,
};
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn movimientos(&self) -> &[Movimiento] {
        &self.movimientos
    }

    pub fn movimiento(&self, id: MovimientoId) -> Option<&Movimiento> {
        self.indices_movimientos
            .por_id
            .get(&id)
            .and_then(|&idx| self.movimientos.get(idx))
    }

    fn iter_pagos_de_deuda(&self, deuda_id: MovimientoId) -> impl Iterator<Item = &Movimiento> {
        self.indices_movimientos
            .pagos_por_deuda
            .get(&deuda_id)
            .into_iter()
            .flat_map(|indices| indices.iter().filter_map(|&idx| self.movimientos.get(idx)))
    }

    pub fn pagos_de_deuda(&self, deuda_id: MovimientoId) -> Vec<&Movimiento> {
        self.iter_pagos_de_deuda(deuda_id).collect()
    }

    pub fn progreso_deuda(&self, deuda: &Movimiento) -> Option<ProgresoDeuda> {
        let es_tarjeta = self
            .cuenta(deuda.cuenta_id)
            .is_some_and(|c| c.tipo == TipoCuenta::TarjetaCredito);
        if !es_tarjeta
            || deuda.transaccion != ClasificacionTransaccion::Gasto
            || deuda.tipo != DireccionFlujo::Salida
        {
            return None;
        }
        let tiene_pagos = self
            .indices_movimientos
            .pagos_por_deuda
            .contains_key(&deuda.id);
        if deuda.estado == EstadoTransaccion::Pendiente
            || deuda.cuotas_totales.is_some()
            || tiene_pagos
        {
            Some(ProgresoDeuda::calcular(
                deuda,
                self.iter_pagos_de_deuda(deuda.id),
            ))
        } else {
            None
        }
    }

    pub fn deuda_vinculada_de(&self, mov: &Movimiento) -> Option<&Movimiento> {
        let deuda_id = mov.deuda_id.or_else(|| {
            mov.movimiento_asociado_id
                .and_then(|asoc_id| self.movimiento(asoc_id))
                .and_then(|asoc| asoc.deuda_id)
        })?;
        self.movimiento(deuda_id)
    }

    pub fn deudas_pendientes_tarjeta(
        &self,
        cuenta_id: CuentaId,
    ) -> Vec<(&Movimiento, ProgresoDeuda)> {
        let Some(cuenta) = self.cuenta(cuenta_id) else {
            return Vec::new();
        };
        if cuenta.tipo != TipoCuenta::TarjetaCredito {
            return Vec::new();
        }
        self.movimientos
            .iter()
            .filter(|m| m.cuenta_id == cuenta_id && m.es_deuda_pendiente_elegible())
            .map(|m| {
                (
                    m,
                    ProgresoDeuda::calcular(m, self.iter_pagos_de_deuda(m.id)),
                )
            })
            .collect()
    }

    /// Devuelve los movimientos del rango `[desde, hasta]` junto con las deudas pendientes
    /// en cuotas vigentes en `hasta` y todos los pagos vinculados a las deudas pendientes en curso.
    /// Evita clonar la ventana si no existen elementos fuera de rango que añadir.
    pub(super) fn movimientos_para_resumen(
        &self,
        desde: PeriodoMensual,
        hasta: PeriodoMensual,
    ) -> Cow<'_, [Movimiento]> {
        let ventana = self.movimientos_entre(desde, hasta);
        if self
            .indices_movimientos
            .deudas_pendientes_con_cuotas
            .is_empty()
            && self.indices_movimientos.pagos_por_deuda.is_empty()
        {
            return Cow::Borrowed(ventana);
        }

        let en_ventana = |mov: &Movimiento| {
            let p = PeriodoMensual::desde_fecha(mov.fecha);
            desde <= hasta && p >= desde && p <= hasta
        };
        let mut extras = Vec::new();
        let mut extras_vistos = HashSet::new();

        // Incluir deudas pendientes con cuotas cuyo plazo estipulado cubra `hasta`.
        for &idx in &self.indices_movimientos.deudas_pendientes_con_cuotas {
            let mov = &self.movimientos[idx];
            if !en_ventana(mov) && mov.vigente_como_pendiente_en(hasta) && extras_vistos.insert(idx)
            {
                extras.push(idx);
            }
        }

        // Incluir pagos vinculados a las deudas pendientes presentes en la ventana o en `extras`.
        let agregar_pagos = |deuda_id: MovimientoId,
                             extras: &mut Vec<usize>,
                             extras_vistos: &mut HashSet<usize>| {
            if let Some(indices) = self.indices_movimientos.pagos_por_deuda.get(&deuda_id) {
                for &idx in indices {
                    let pago = &self.movimientos[idx];
                    if !en_ventana(pago) && extras_vistos.insert(idx) {
                        extras.push(idx);
                    }
                }
            }
        };
        for mov in ventana {
            if mov.estado == EstadoTransaccion::Pendiente {
                agregar_pagos(mov.id, &mut extras, &mut extras_vistos);
            }
        }
        let n_deudas_extra = extras.len();
        for i in 0..n_deudas_extra {
            let deuda = &self.movimientos[extras[i]];
            if deuda.estado == EstadoTransaccion::Pendiente {
                agregar_pagos(deuda.id, &mut extras, &mut extras_vistos);
            }
        }

        if extras.is_empty() {
            return Cow::Borrowed(ventana);
        }

        let mut resultado = Vec::with_capacity(ventana.len() + extras.len());
        resultado.extend_from_slice(ventana);
        resultado.extend(extras.into_iter().map(|idx| self.movimientos[idx].clone()));
        Cow::Owned(resultado)
    }

    pub fn categoria_movimiento(&self, movimiento: &Movimiento) -> String {
        if matches!(
            movimiento.transaccion,
            ClasificacionTransaccion::Transferencia
        ) {
            return "Entre cuentas".into();
        }
        match movimiento.categoria_id {
            None => "Sin categoría".to_string(),
            Some(cat_id) => self
                .categorias_por_id
                .get(&cat_id)
                .and_then(|&idx| self.categorias.get(idx))
                .map(|c| c.nombre.clone())
                .unwrap_or_else(|| format!("Categoría #{}", cat_id)),
        }
    }

    pub fn registrar_movimiento(
        &mut self,
        solicitud: SolicitudMovimiento,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let mov = self.ejecutar_transaccion("registrar_movimiento", cx, |db| {
            let mut repo_cta = db.cuentas();
            let repo_cat = db.categorias();
            let mut repo_mov = db.movimientos();
            ServicioMovimientos::registrar(&mut repo_cta, &repo_cat, &mut repo_mov, solicitud)
        })?;
        tracing::info!(
            id = %mov.id,
            cuenta_id = %mov.cuenta_id,
            categoria_id = ?mov.categoria_id,
            moneda = %mov.monto.moneda.codigo,
            tipo = ?mov.tipo,
            estado = ?mov.estado,
            cuotas_totales = ?mov.cuotas_totales,
            "Movimiento registrado"
        );
        Ok(mov)
    }

    pub fn actualizar_movimiento(
        &mut self,
        id: MovimientoId,
        solicitud: SolicitudMovimiento,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let mov = self.ejecutar_transaccion("actualizar_movimiento", cx, |db| {
            let mut repo_cta = db.cuentas();
            let repo_cat = db.categorias();
            let mut repo_mov = db.movimientos();
            ServicioMovimientos::actualizar(&mut repo_cta, &repo_cat, &mut repo_mov, id, solicitud)
        })?;
        tracing::info!(
            id = %mov.id,
            cuenta_id = %mov.cuenta_id,
            categoria_id = ?mov.categoria_id,
            moneda = %mov.monto.moneda.codigo,
            tipo = ?mov.tipo,
            estado = ?mov.estado,
            cuotas_totales = ?mov.cuotas_totales,
            "Movimiento actualizado"
        );
        Ok(mov)
    }

    pub fn eliminar_movimiento(
        &mut self,
        id: MovimientoId,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let mov = self.ejecutar_transaccion("eliminar_movimiento", cx, |db| {
            let mut repo_cta = db.cuentas();
            let mut repo_mov = db.movimientos();
            ServicioMovimientos::eliminar(&mut repo_cta, &mut repo_mov, id)
        })?;
        tracing::info!(
            id = %mov.id,
            cuenta_id = %mov.cuenta_id,
            moneda = %mov.monto.moneda.codigo,
            "Movimiento eliminado"
        );
        Ok(mov)
    }

    pub fn transferir(
        &mut self,
        solicitud: SolicitudTransferencia,
        cx: &mut Context<Self>,
    ) -> Result<(Movimiento, Movimiento), ErrorFinanzas> {
        let (salida, entrada) = self.ejecutar_transaccion("transferir", cx, |db| {
            let mut repo_cta = db.cuentas();
            let mut repo_mov = db.movimientos();
            ServicioTransferencias::transferir(&mut repo_cta, &mut repo_mov, solicitud)
        })?;
        tracing::info!(
            salida_id = %salida.id,
            entrada_id = %entrada.id,
            cuenta_origen = %salida.cuenta_id,
            cuenta_destino = %entrada.cuenta_id,
            moneda = %salida.monto.moneda.codigo,
            estado = ?salida.estado,
            deuda_id = ?entrada.deuda_id,
            "Transferencia registrada"
        );
        Ok((salida, entrada))
    }
}
