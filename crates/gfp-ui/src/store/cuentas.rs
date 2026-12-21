use std::collections::HashSet;

use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, NuevaCuenta, TipoCuenta};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gpui_kit::Context;

use super::AppStore;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DisponibilidadInversion {
    #[default]
    SinCuentasInversion,
    SinContraparteLiquida,
    Disponible,
}

impl DisponibilidadInversion {
    pub fn hay_cuentas_inversion(self) -> bool {
        !matches!(self, Self::SinCuentasInversion)
    }

    pub fn motivo_no_disponible(self) -> Option<&'static str> {
        match self {
            Self::SinCuentasInversion => {
                Some("Crea una cuenta de tipo Inversión en Cuentas primero")
            }
            Self::SinContraparteLiquida => {
                Some("Registra una cuenta de Banco o Efectivo en la misma moneda de tu inversión")
            }
            Self::Disponible => None,
        }
    }
}

#[derive(Default)]
pub(super) struct ResumenCuentas {
    monedas_liquidas: HashSet<String>,
    cuentas_operativas: usize,
    disponibilidad_inversion: DisponibilidadInversion,
}

impl ResumenCuentas {
    pub(super) fn construir(cuentas: &[Cuenta]) -> Self {
        let mut monedas_liquidas = HashSet::new();
        let mut cuentas_operativas = 0;
        let mut hay_inversion = false;

        for c in cuentas {
            if c.tipo.es_liquida() {
                monedas_liquidas.insert(c.moneda.codigo.clone());
            }
            if c.tipo.es_operativa() {
                cuentas_operativas += 1;
            } else {
                hay_inversion = true;
            }
        }

        let disponibilidad_inversion = if !hay_inversion {
            DisponibilidadInversion::SinCuentasInversion
        } else if cuentas.iter().any(|c| {
            c.tipo.es_inversion() && monedas_liquidas.contains(c.moneda.codigo.as_str())
        }) {
            DisponibilidadInversion::Disponible
        } else {
            DisponibilidadInversion::SinContraparteLiquida
        };

        Self {
            monedas_liquidas,
            cuentas_operativas,
            disponibilidad_inversion,
        }
    }

    pub(super) fn puede_transferir(&self) -> bool {
        self.cuentas_operativas >= 2
    }

    pub(super) fn puede_operar_cuenta_inversion(&self, cuenta: &Cuenta) -> bool {
        cuenta.tipo.es_inversion()
            && self
                .monedas_liquidas
                .contains(cuenta.moneda.codigo.as_str())
    }
}

impl AppStore {
    pub fn cuentas(&self) -> &[Cuenta] {
        &self.cuentas
    }

    pub fn puede_transferir(&self) -> bool {
        self.resumen_cuentas.puede_transferir()
    }

    pub fn disponibilidad_inversion(&self) -> DisponibilidadInversion {
        self.resumen_cuentas.disponibilidad_inversion
    }

    pub fn puede_operar_cuenta_inversion(&self, cuenta: &Cuenta) -> bool {
        self.resumen_cuentas.puede_operar_cuenta_inversion(cuenta)
    }

    pub fn tiene_cuenta_operativa_para_pago(
        &self,
        cuenta_deuda_id: CuentaId,
        moneda: &Moneda,
    ) -> bool {
        self.cuentas.iter().any(|c| {
            c.id != cuenta_deuda_id && c.misma_moneda(moneda) && c.tipo.es_operativa()
        })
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

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, TipoCuenta};

    use super::{DisponibilidadInversion, ResumenCuentas};

    #[test]
    fn resumen_cuentas_calcula_disponibilidad_inversion_y_transferencias() {
        let cop = Moneda {
            codigo: "COP".into(),
            decimales: 0,
        };
        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        let cuenta = |id, nombre: &str, tipo, moneda: &Moneda| Cuenta {
            id: CuentaId(id),
            nombre: nombre.into(),
            tipo,
            moneda: moneda.clone(),
            saldo: 0,
        };

        let visa = cuenta(1, "Visa", TipoCuenta::TarjetaCredito, &cop);
        let efectivo = cuenta(2, "Efectivo", TipoCuenta::Efectivo, &cop);
        let banco = cuenta(3, "Banco", TipoCuenta::Banco, &cop);
        let fondo_usd = cuenta(4, "ETF USD", TipoCuenta::Inversion, &usd);
        let fondo_cop = cuenta(5, "CDT COP", TipoCuenta::Inversion, &cop);

        // Sin cuentas de inversión
        let solo_operativas = ResumenCuentas::construir(&[banco.clone(), efectivo.clone()]);
        assert!(solo_operativas.puede_transferir());
        assert_eq!(
            solo_operativas.disponibilidad_inversion,
            DisponibilidadInversion::SinCuentasInversion
        );
        assert!(!solo_operativas.disponibilidad_inversion.hay_cuentas_inversion());
        assert!(
            solo_operativas
                .disponibilidad_inversion
                .motivo_no_disponible()
                .is_some()
        );

        // Tarjeta de crédito + inversión en misma moneda NO habilita invertir ni transferir
        let solo_tarjeta_e_inv = ResumenCuentas::construir(&[visa.clone(), fondo_cop.clone()]);
        assert!(!solo_tarjeta_e_inv.puede_transferir());
        assert_eq!(
            solo_tarjeta_e_inv.disponibilidad_inversion,
            DisponibilidadInversion::SinContraparteLiquida
        );
        assert!(solo_tarjeta_e_inv.disponibilidad_inversion.hay_cuentas_inversion());
        assert!(
            solo_tarjeta_e_inv
                .disponibilidad_inversion
                .motivo_no_disponible()
                .is_some()
        );
        assert!(!solo_tarjeta_e_inv.puede_operar_cuenta_inversion(&fondo_cop));

        // Con contraparte líquida en COP pero no en USD
        let mixtas = ResumenCuentas::construir(&[
            visa,
            efectivo,
            banco.clone(),
            fondo_usd.clone(),
            fondo_cop.clone(),
        ]);
        assert!(mixtas.puede_transferir());
        assert_eq!(
            mixtas.disponibilidad_inversion,
            DisponibilidadInversion::Disponible
        );
        assert_eq!(mixtas.disponibilidad_inversion.motivo_no_disponible(), None);
        assert!(mixtas.puede_operar_cuenta_inversion(&fondo_cop));
        assert!(!mixtas.puede_operar_cuenta_inversion(&fondo_usd));
        assert!(!mixtas.puede_operar_cuenta_inversion(&banco));
    }
}
