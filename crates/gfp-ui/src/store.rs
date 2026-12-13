use std::collections::BTreeMap;

use gfp_config::{AparienciaConfig, Configuracion, DirectorioApp};
use gfp_db::BaseDatosSqlite;
use gfp_dominio::entidades::{
    Categoria, CategoriaId, Cuenta, CuentaId, DireccionFlujo, Moneda, Movimiento, MovimientoId,
    NuevaCategoria, NuevaCuenta, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::{ServicioMovimientos, SolicitudMovimiento};
use gfp_dominio::servicios::transferencia_servicio::{
    ServicioTransferencias, SolicitudTransferencia,
};
use gpui_kit::*;

#[derive(Debug, Clone, Copy)]
pub enum AppStoreEvent {
    Actualizado,
}

pub struct AppStore {
    directorio: DirectorioApp,
    config: Configuracion,
    db: BaseDatosSqlite,
    ruta_db: String,
    monedas: Vec<Moneda>,
    categorias: Vec<Categoria>,
    cuentas: Vec<Cuenta>,
    movimientos: Vec<Movimiento>,
    ultimo_error: Option<String>,
}

impl EventEmitter<AppStoreEvent> for AppStore {}

impl AppStore {
    pub fn abrir(
        directorio: DirectorioApp,
        config: Configuracion,
        ruta_db: impl Into<String>,
    ) -> Result<Self, ErrorFinanzas> {
        let ruta_db = ruta_db.into();
        let db = BaseDatosSqlite::abrir(&ruta_db)?;
        let mut store = Self {
            directorio,
            config,
            db,
            ruta_db,
            monedas: Vec::new(),
            categorias: Vec::new(),
            cuentas: Vec::new(),
            movimientos: Vec::new(),
            ultimo_error: None,
        };
        store.cargar_datos()?;
        Ok(store)
    }

    fn cargar_datos(&mut self) -> Result<(), ErrorFinanzas> {
        let repo_monedas = self.db.monedas();
        let repo_categorias = self.db.categorias();
        let repo_cuentas = self.db.cuentas();
        let repo_movimientos = self.db.movimientos();

        self.monedas = ServicioMonedas::listar(&repo_monedas)?;
        self.categorias = ServicioCategorias::listar(&repo_categorias)?;
        self.cuentas = ServicioCuentas::listar(&repo_cuentas)?;
        self.movimientos = ServicioMovimientos::listar(&repo_movimientos)?;
        self.ultimo_error = None;
        Ok(())
    }

    pub fn recargar(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.cargar_datos() {
            self.ultimo_error = Some(err.to_string());
        }
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
    }

    pub fn ruta_db(&self) -> &str {
        &self.ruta_db
    }

    pub fn directorio(&self) -> &DirectorioApp {
        &self.directorio
    }

    pub fn configuracion(&self) -> &Configuracion {
        &self.config
    }

    pub fn formato_fecha(&self) -> gfp_config::FormatoFecha {
        self.config.formato.formato_fecha
    }

    pub fn formato_numero(&self) -> gfp_config::FormatoNumero {
        self.config.formato.formato_numero
    }

    pub fn guardar_interfaz(
        &mut self,
        apariencia: AparienciaConfig,
        formato: gfp_config::FormatoConfig,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.config
            .guardar_interfaz(&self.directorio, apariencia, formato)?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(())
    }

    pub fn monedas(&self) -> &[Moneda] {
        &self.monedas
    }

    pub fn moneda_en_uso(&self, codigo: &str) -> bool {
        self.cuentas.iter().any(|c| c.moneda.codigo == codigo)
    }

    pub fn categorias(&self) -> &[Categoria] {
        &self.categorias
    }

    pub fn cuentas(&self) -> &[Cuenta] {
        &self.cuentas
    }

    pub fn movimientos(&self) -> &[Movimiento] {
        &self.movimientos
    }

    pub fn ultimo_error(&self) -> Option<&str> {
        self.ultimo_error.as_deref()
    }

    pub fn nombre_cuenta(&self, id: CuentaId) -> String {
        self.cuentas
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.nombre.clone())
            .unwrap_or_else(|| format!("Cuenta #{}", id))
    }

    pub fn categoria_movimiento(&self, movimiento: &Movimiento) -> String {
        if matches!(
            movimiento.transaccion,
            gfp_dominio::entidades::ClasificacionTransaccion::Transferencia
        ) {
            return "Entre cuentas".into();
        }
        match movimiento.categoria_id {
            None => "Sin categoría".to_string(),
            Some(cat_id) => self
                .categorias
                .iter()
                .find(|c| c.id == cat_id)
                .map(|c| c.nombre.clone())
                .unwrap_or_else(|| format!("Categoría #{}", cat_id)),
        }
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

    // ============================================================
    // CRUD CATEGORÍAS
    // ============================================================

    pub fn crear_categoria(
        &mut self,
        nombre: String,
        tipo: DireccionFlujo,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        let mut repo = self.db.categorias();
        let creada = ServicioCategorias::crear(&mut repo, NuevaCategoria { nombre, tipo })?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(creada)
    }

    pub fn actualizar_categoria(
        &mut self,
        id: CategoriaId,
        nombre: String,
        tipo: DireccionFlujo,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        let mut repo = self.db.categorias();
        let actualizada = ServicioCategorias::actualizar(&mut repo, id, nombre, tipo)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(actualizada)
    }

    pub fn eliminar_categoria(
        &mut self,
        id: CategoriaId,
        cx: &mut Context<Self>,
    ) -> Result<Categoria, ErrorFinanzas> {
        let mut repo_cat = self.db.categorias();
        let repo_mov = self.db.movimientos();
        let eliminada = ServicioCategorias::eliminar(&mut repo_cat, &repo_mov, id)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(eliminada)
    }

    // ============================================================
    // CRUD MONEDAS
    // ============================================================

    pub fn crear_moneda(
        &mut self,
        codigo: String,
        decimales: u8,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mut repo = self.db.monedas();
        let creada = ServicioMonedas::crear(&mut repo, Moneda { codigo, decimales })?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(creada)
    }

    pub fn actualizar_moneda(
        &mut self,
        codigo: &str,
        decimales: u8,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mut repo_mon = self.db.monedas();
        let repo_cta = self.db.cuentas();
        let actualizada = ServicioMonedas::actualizar(&mut repo_mon, &repo_cta, codigo, decimales)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(actualizada)
    }

    pub fn eliminar_moneda(
        &mut self,
        codigo: &str,
        cx: &mut Context<Self>,
    ) -> Result<Moneda, ErrorFinanzas> {
        let mut repo_mon = self.db.monedas();
        let repo_cta = self.db.cuentas();
        let eliminada = ServicioMonedas::eliminar(&mut repo_mon, &repo_cta, codigo)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(eliminada)
    }

    // ============================================================
    // CRUD CUENTAS
    // ============================================================

    pub fn crear_cuenta(
        &mut self,
        nueva: NuevaCuenta,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let repo_mon = self.db.monedas();
        let creada = ServicioCuentas::crear(&mut repo_cta, &repo_mon, nueva)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(creada)
    }

    pub fn actualizar_cuenta(
        &mut self,
        id: CuentaId,
        nombre: String,
        tipo: TipoCuenta,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let actualizada = ServicioCuentas::actualizar(&mut repo_cta, id, nombre, tipo)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(actualizada)
    }

    pub fn eliminar_cuenta(
        &mut self,
        id: CuentaId,
        cx: &mut Context<Self>,
    ) -> Result<Cuenta, ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let eliminada = ServicioCuentas::eliminar(&mut repo_cta, id)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(eliminada)
    }

    // ============================================================
    // MOVIMIENTOS Y TRANSFERENCIAS
    // ============================================================

    pub fn registrar_movimiento(
        &mut self,
        solicitud: SolicitudMovimiento,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let repo_cat = self.db.categorias();
        let mut repo_mov = self.db.movimientos();

        let registrado = self.db.ejecutar_en_transaccion(|| {
            ServicioMovimientos::registrar(&mut repo_cta, &repo_cat, &mut repo_mov, solicitud)
        })?;

        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(registrado)
    }

    pub fn actualizar_movimiento(
        &mut self,
        id: MovimientoId,
        solicitud: SolicitudMovimiento,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let repo_cat = self.db.categorias();
        let mut repo_mov = self.db.movimientos();

        let actualizado = self.db.ejecutar_en_transaccion(|| {
            ServicioMovimientos::actualizar(&mut repo_cta, &repo_cat, &mut repo_mov, id, solicitud)
        })?;

        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(actualizado)
    }

    pub fn eliminar_movimiento(
        &mut self,
        id: MovimientoId,
        cx: &mut Context<Self>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let mut repo_mov = self.db.movimientos();

        let eliminado = self.db.ejecutar_en_transaccion(|| {
            ServicioMovimientos::eliminar(&mut repo_cta, &mut repo_mov, id)
        })?;

        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(eliminado)
    }

    pub fn transferir(
        &mut self,
        solicitud: SolicitudTransferencia,
        cx: &mut Context<Self>,
    ) -> Result<(Movimiento, Movimiento), ErrorFinanzas> {
        let mut repo_cta = self.db.cuentas();
        let mut repo_mov = self.db.movimientos();

        let resultado = self.db.ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(&mut repo_cta, &mut repo_mov, solicitud)
        })?;

        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(resultado)
    }
}
