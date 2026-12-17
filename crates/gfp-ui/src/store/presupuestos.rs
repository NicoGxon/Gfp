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
        ServicioPresupuestos::calcular_resumen_mensual(
            periodo,
            moneda.clone(),
            &self.categorias,
            &self.presupuestos,
            self.movimientos_del_periodo(periodo),
        )
    }

    pub fn definir_presupuesto(
        &mut self,
        solicitud: SolicitudPresupuesto,
        cx: &mut Context<Self>,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let repo_cat = db.categorias();
            let repo_mon = db.monedas();
            let mut repo_pres = db.presupuestos();
            ServicioPresupuestos::definir(&repo_cat, &repo_mon, &mut repo_pres, solicitud)
        })
    }

    pub fn actualizar_presupuesto(
        &mut self,
        id: PresupuestoId,
        nuevo_monto: i64,
        cx: &mut Context<Self>,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_pres = db.presupuestos();
            ServicioPresupuestos::actualizar(&mut repo_pres, id, nuevo_monto)
        })
    }

    pub fn eliminar_presupuesto(
        &mut self,
        id: PresupuestoId,
        cx: &mut Context<Self>,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_pres = db.presupuestos();
            ServicioPresupuestos::eliminar(&mut repo_pres, id)
        })
    }

    pub fn copiar_presupuesto_mes(
        &mut self,
        origen: PeriodoMensual,
        destino: PeriodoMensual,
        codigo_moneda: &str,
        cx: &mut Context<Self>,
    ) -> Result<ResultadoCopiaPresupuesto, ErrorFinanzas> {
        let codigo_moneda = codigo_moneda.to_string();
        self.ejecutar_transaccion(cx, |db| {
            let mut repo_pres = db.presupuestos();
            let repo_mon = db.monedas();
            ServicioPresupuestos::copiar_mes(
                &mut repo_pres,
                &repo_mon,
                origen,
                destino,
                &codigo_moneda,
            )
        })
    }
}
