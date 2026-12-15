use gfp_dominio::entidades::Moneda;
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn monedas(&self) -> &[Moneda] {
        &self.monedas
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
        self.ejecutar_mutacion(cx, |db| {
            let mut repo = db.monedas();
            ServicioMonedas::crear(&mut repo, Moneda { codigo, decimales })
        })
    }

    pub fn actualizar_moneda(
        &mut self,
        codigo: &str,
        decimales: u8,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_mon = db.monedas();
            let repo_cta = db.cuentas();
            let repo_pres = db.presupuestos();
            ServicioMonedas::actualizar(&mut repo_mon, &repo_cta, &repo_pres, codigo, decimales)
        })
    }

    pub fn eliminar_moneda(
        &mut self,
        codigo: &str,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_mon = db.monedas();
            let repo_cta = db.cuentas();
            let repo_pres = db.presupuestos();
            ServicioMonedas::eliminar(&mut repo_mon, &repo_cta, &repo_pres, codigo)
        })
    }
}
