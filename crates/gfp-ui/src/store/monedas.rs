use gfp_dominio::entidades::Moneda;
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn monedas(&self) -> &[Moneda] {
        &self.monedas
    }

    pub fn existe_moneda(&self, codigo: &str) -> bool {
        self.monedas.iter().any(|m| m.codigo == codigo)
    }

    /// La selección manual tiene prioridad sobre la preferencia de la aplicación.
    pub fn moneda_activa(&self, seleccion: Option<&str>) -> Option<&Moneda> {
        let preferida = self.config.formato.moneda_predeterminada.as_deref();
        [seleccion, preferida]
            .into_iter()
            .flatten()
            .find_map(|codigo| self.monedas.iter().find(|m| m.codigo == codigo))
            .or_else(|| self.monedas.first())
    }

    pub fn moneda_en_uso(&self, codigo: &str) -> bool {
        self.cuentas.iter().any(|c| c.moneda.codigo == codigo)
            || self
                .presupuestos
                .iter()
                .any(|p| p.monto.moneda.codigo == codigo)
    }

    pub fn crear_moneda(
        &mut self,
        codigo: String,
        decimales: u8,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mon = self.ejecutar_mutacion("crear_moneda", cx, |db| {
            let mut repo = db.monedas();
            ServicioMonedas::crear(&mut repo, Moneda { codigo, decimales })
        })?;
        tracing::info!(codigo = %mon.codigo, decimales = mon.decimales, "Moneda creada");
        Ok(mon)
    }

    pub fn actualizar_moneda(
        &mut self,
        codigo: &str,
        decimales: u8,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mon = self.ejecutar_mutacion("actualizar_moneda", cx, |db| {
            let mut repo_mon = db.monedas();
            let repo_cta = db.cuentas();
            let repo_pres = db.presupuestos();
            ServicioMonedas::actualizar(&mut repo_mon, &repo_cta, &repo_pres, codigo, decimales)
        })?;
        tracing::info!(
            codigo = %mon.codigo,
            decimales = mon.decimales,
            "Moneda actualizada"
        );
        Ok(mon)
    }

    pub fn eliminar_moneda(
        &mut self,
        codigo: &str,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mon = self.ejecutar_mutacion("eliminar_moneda", cx, |db| {
            let mut repo_mon = db.monedas();
            let repo_cta = db.cuentas();
            let repo_pres = db.presupuestos();
            ServicioMonedas::eliminar(&mut repo_mon, &repo_cta, &repo_pres, codigo)
        })?;
        tracing::info!(codigo = %mon.codigo, "Moneda eliminada");
        Ok(mon)
    }
}
