use gfp_dominio::entidades::{
    Moneda, PeriodoMensual, Presupuesto, PresupuestoId, ResumenPresupuestoMensual,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::presupuesto_servicio::{
    ResultadoCopiaPresupuesto, ServicioPresupuestos, SolicitudPresupuesto,
};
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn presupuestos(&self) -> &[Presupuesto] {
        &self.presupuestos
    }

    pub fn tiene_presupuestos_en_periodo(
        &self,
        periodo: PeriodoMensual,
        codigo_moneda: &str,
    ) -> bool {
        self.presupuestos
            .iter()
            .any(|p| p.periodo == periodo && p.monto.moneda.codigo == codigo_moneda)
    }

    pub fn resumen_presupuesto_mensual(
        &self,
        periodo: PeriodoMensual,
        moneda: &Moneda,
    ) -> Result<ResumenPresupuestoMensual, ErrorFinanzas> {
        let movimientos = self.movimientos_para_resumen(periodo, periodo);
        ServicioPresupuestos::calcular_resumen_mensual(
            periodo,
            moneda.clone(),
            &self.categorias,
            &self.presupuestos,
            &movimientos,
        )
    }

    pub fn definir_presupuesto(
        &mut self,
        solicitud: SolicitudPresupuesto,
        cx: &mut Context<Self>,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        let p = self.ejecutar_mutacion("definir_presupuesto", cx, |db| {
            let repo_cat = db.categorias();
            let repo_mon = db.monedas();
            let mut repo_pres = db.presupuestos();
            ServicioPresupuestos::definir(&repo_cat, &repo_mon, &mut repo_pres, solicitud)
        })?;
        tracing::info!(
            id = %p.id,
            periodo = %p.periodo,
            categoria_id = %p.categoria_id,
            moneda = %p.monto.moneda.codigo,
            "Presupuesto definido"
        );
        Ok(p)
    }

    pub fn actualizar_presupuesto(
        &mut self,
        id: PresupuestoId,
        nuevo_monto: i64,
        cx: &mut Context<Self>,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        let p = self.ejecutar_mutacion("actualizar_presupuesto", cx, |db| {
            let mut repo_pres = db.presupuestos();
            ServicioPresupuestos::actualizar(&mut repo_pres, id, nuevo_monto)
        })?;
        tracing::info!(
            id = %p.id,
            periodo = %p.periodo,
            categoria_id = %p.categoria_id,
            moneda = %p.monto.moneda.codigo,
            "Presupuesto actualizado"
        );
        Ok(p)
    }

    pub fn eliminar_presupuesto(
        &mut self,
        id: PresupuestoId,
        cx: &mut Context<Self>,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        let p = self.ejecutar_mutacion("eliminar_presupuesto", cx, |db| {
            let mut repo_pres = db.presupuestos();
            ServicioPresupuestos::eliminar(&mut repo_pres, id)
        })?;
        tracing::info!(
            id = %p.id,
            periodo = %p.periodo,
            categoria_id = %p.categoria_id,
            moneda = %p.monto.moneda.codigo,
            "Presupuesto eliminado"
        );
        Ok(p)
    }

    pub fn copiar_presupuesto_mes(
        &mut self,
        origen: PeriodoMensual,
        destino: PeriodoMensual,
        codigo_moneda: &str,
        cx: &mut Context<Self>,
    ) -> Result<ResultadoCopiaPresupuesto, ErrorFinanzas> {
        let moneda = codigo_moneda.to_string();
        let res = self.ejecutar_transaccion("copiar_presupuesto_mes", cx, |db| {
            let mut repo_pres = db.presupuestos();
            let repo_mon = db.monedas();
            ServicioPresupuestos::copiar_mes(
                &mut repo_pres,
                &repo_mon,
                origen,
                destino,
                &moneda,
            )
        })?;
        tracing::info!(
            origen = %origen,
            destino = %destino,
            moneda = %codigo_moneda,
            copiados = res.copiados,
            omitidos = res.omitidos,
            "Presupuesto mensual copiado"
        );
        Ok(res)
    }
}
