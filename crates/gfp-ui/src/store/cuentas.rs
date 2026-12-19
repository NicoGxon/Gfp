use gfp_dominio::entidades::{Cuenta, CuentaId, NuevaCuenta, TipoCuenta};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn cuentas(&self) -> &[Cuenta] {
        &self.cuentas
    }

    pub fn existe_cuenta(&self, id: CuentaId) -> bool {
        self.cuentas_por_id.contains_key(&id)
    }

    pub fn cuenta(&self, id: CuentaId) -> Option<&Cuenta> {
        self.cuentas_por_id
            .get(&id)
            .and_then(|&idx| self.cuentas.get(idx))
    }

    pub fn nombre_cuenta(&self, id: CuentaId) -> String {
        self.cuenta(id)
            .map(|c| c.nombre.clone())
            .unwrap_or_else(|| format!("Cuenta #{}", id))
    }

    pub fn crear_cuenta(
        &mut self,
        nueva: NuevaCuenta,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let cuenta = self.ejecutar_mutacion("crear_cuenta", cx, |db| {
            let mut repo_cta = db.cuentas();
            let repo_mon = db.monedas();
            ServicioCuentas::crear(&mut repo_cta, &repo_mon, nueva)
        })?;
        tracing::info!(
            id = %cuenta.id,
            tipo = ?cuenta.tipo,
            moneda = %cuenta.moneda.codigo,
            "Cuenta creada"
        );
        Ok(cuenta)
    }

    pub fn actualizar_cuenta(
        &mut self,
        id: CuentaId,
        nombre: String,
        tipo: TipoCuenta,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let cuenta = self.ejecutar_mutacion("actualizar_cuenta", cx, |db| {
            let mut repo_cta = db.cuentas();
            ServicioCuentas::actualizar(&mut repo_cta, id, nombre, tipo)
        })?;
        tracing::info!(
            id = %cuenta.id,
            tipo = ?cuenta.tipo,
            moneda = %cuenta.moneda.codigo,
            "Cuenta actualizada"
        );
        Ok(cuenta)
    }

    pub fn eliminar_cuenta(
        &mut self,
        id: CuentaId,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let cuenta = self.ejecutar_mutacion("eliminar_cuenta", cx, |db| {
            let mut repo_cta = db.cuentas();
            ServicioCuentas::eliminar(&mut repo_cta, id)
        })?;
        tracing::info!(
            id = %cuenta.id,
            moneda = %cuenta.moneda.codigo,
            "Cuenta eliminada"
        );
        Ok(cuenta)
    }
}
