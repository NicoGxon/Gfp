use gfp_dominio::entidades::{ClasificacionTransaccion, Movimiento, MovimientoId};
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
        self.ejecutar_transaccion(cx, |db| {
            let mut repo_cta = db.cuentas();
            let repo_cat = db.categorias();
            let mut repo_mov = db.movimientos();
            ServicioMovimientos::registrar(&mut repo_cta, &repo_cat, &mut repo_mov, solicitud)
        })
    }

    pub fn actualizar_movimiento(
        &mut self,
        id: MovimientoId,
        solicitud: SolicitudMovimiento,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        self.ejecutar_transaccion(cx, |db| {
            let mut repo_cta = db.cuentas();
            let repo_cat = db.categorias();
            let mut repo_mov = db.movimientos();
            ServicioMovimientos::actualizar(&mut repo_cta, &repo_cat, &mut repo_mov, id, solicitud)
        })
    }

    pub fn eliminar_movimiento(
        &mut self,
        id: MovimientoId,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        self.ejecutar_transaccion(cx, |db| {
            let mut repo_cta = db.cuentas();
            let mut repo_mov = db.movimientos();
            ServicioMovimientos::eliminar(&mut repo_cta, &mut repo_mov, id)
        })
    }

    pub fn transferir(
        &mut self,
        solicitud: SolicitudTransferencia,
        cx: &mut Context<Self>,
    ) -> Result<(Movimiento, Movimiento), ErrorFinanzas> {
        self.ejecutar_transaccion(cx, |db| {
            let mut repo_cta = db.cuentas();
            let mut repo_mov = db.movimientos();
            ServicioTransferencias::transferir(&mut repo_cta, &mut repo_mov, solicitud)
        })
    }
}
