use std::collections::BTreeMap;

use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, NuevaCuenta, TipoCuenta};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gpui_kit::Context;

use super::AppStore;

impl AppStore {
    pub fn cuentas(&self) -> &[Cuenta] {
        &self.cuentas
    }

    pub fn nombre_cuenta(&self, id: CuentaId) -> String {
        self.cuentas
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.nombre.clone())
            .unwrap_or_else(|| format!("Cuenta #{}", id))
    }

    pub fn totales_por_moneda(&self) -> Vec<(Moneda, i64)> {
        let mut acumulados: BTreeMap<String, (Moneda, i64)> = BTreeMap::new();
        for cuenta in &self.cuentas {
            acumulados
                .entry(cuenta.moneda.codigo.clone())
                .and_modify(|(_, total)| *total = total.saturating_add(cuenta.saldo))
                .or_insert_with(|| (cuenta.moneda.clone(), cuenta.saldo));
        }
        acumulados.into_values().collect()
    }

    pub fn crear_cuenta(
        &mut self,
        nueva: NuevaCuenta,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_cta = db.cuentas();
            let repo_mon = db.monedas();
            ServicioCuentas::crear(&mut repo_cta, &repo_mon, nueva)
        })
    }

    pub fn actualizar_cuenta(
        &mut self,
        id: CuentaId,
        nombre: String,
        tipo: TipoCuenta,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_cta = db.cuentas();
            ServicioCuentas::actualizar(&mut repo_cta, id, nombre, tipo)
        })
    }

    pub fn eliminar_cuenta(
        &mut self,
        id: CuentaId,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| {
            let mut repo_cta = db.cuentas();
            ServicioCuentas::eliminar(&mut repo_cta, id)
        })
    }
}
