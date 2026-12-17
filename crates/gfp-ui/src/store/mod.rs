mod bases_de_datos;
mod categorias;
mod cuentas;
mod monedas;
mod movimientos;
mod presupuestos;

#[cfg(test)]
mod tests;

use gfp_config::{AparienciaConfig, Configuracion, DirectorioApp};
use gfp_db::BaseDatosSqlite;
use gfp_dominio::entidades::{
    Categoria, Cuenta, Moneda, Movimiento, NaiveDate, PeriodoMensual, Presupuesto,
    ResumenConPresupuesto,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::ServicioMovimientos;
use gfp_dominio::servicios::presupuesto_servicio::ServicioPresupuestos;
use gfp_dominio::servicios::resumen_servicio::ServicioResumen;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStoreEvent {
    Actualizado,
    BaseDatosCambiada,
}

pub(super) struct DatosCargados {
    monedas: Vec<Moneda>,
    categorias: Vec<Categoria>,
    cuentas: Vec<Cuenta>,
    movimientos: Vec<Movimiento>,
    presupuestos: Vec<Presupuesto>,
}

pub struct AppStore {
    directorio: DirectorioApp,
    config: Configuracion,
    db: Option<BaseDatosSqlite>,
    ruta_db: String,
    monedas: Vec<Moneda>,
    categorias: Vec<Categoria>,
    cuentas: Vec<Cuenta>,
    movimientos: Vec<Movimiento>,
    presupuestos: Vec<Presupuesto>,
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
            db: Some(db),
            ruta_db,
            monedas: Vec::new(),
            categorias: Vec::new(),
            cuentas: Vec::new(),
            movimientos: Vec::new(),
            presupuestos: Vec::new(),
            ultimo_error: None,
        };
        store.cargar_datos()?;
        Ok(store)
    }

    pub fn recargar(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.cargar_datos() {
            self.ultimo_error = Some(err.to_string());
        }
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
    }

    pub fn resumen_con_presupuesto(
        &self,
        periodo: PeriodoMensual,
        hoy: NaiveDate,
        moneda: &Moneda,
    ) -> Result<ResumenConPresupuesto, ErrorFinanzas> {
        ServicioResumen::calcular_con_presupuesto(
            periodo,
            hoy,
            moneda.clone(),
            &self.cuentas,
            &self.categorias,
            &self.presupuestos,
            &self.movimientos,
        )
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

    pub fn ultimo_error(&self) -> Option<&str> {
        self.ultimo_error.as_deref()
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

    pub(super) fn db(&self) -> Result<&BaseDatosSqlite, ErrorFinanzas> {
        self.db.as_ref().ok_or_else(|| {
            ErrorFinanzas::Persistencia(
                "No hay una conexión activa a la base de datos. Selecciona otra base o reinicia GFP."
                    .into(),
            )
        })
    }

    pub(super) fn cargar_desde(db: &BaseDatosSqlite) -> Result<DatosCargados, ErrorFinanzas> {
        let repo_monedas = db.monedas();
        let repo_categorias = db.categorias();
        let repo_cuentas = db.cuentas();
        let repo_movimientos = db.movimientos();
        let repo_presupuestos = db.presupuestos();

        // Ordenar al cargar, no en cada render. El id desempata los movimientos del mismo día.
        let mut movimientos = ServicioMovimientos::listar(&repo_movimientos)?;
        movimientos.sort_unstable_by_key(|m| (m.fecha, m.id));
        Ok(DatosCargados {
            monedas: ServicioMonedas::listar(&repo_monedas)?,
            categorias: ServicioCategorias::listar(&repo_categorias)?,
            cuentas: ServicioCuentas::listar(&repo_cuentas)?,
            movimientos,
            presupuestos: ServicioPresupuestos::listar(&repo_presupuestos)?,
        })
    }

    pub(super) fn aplicar_datos(&mut self, datos: DatosCargados) {
        self.monedas = datos.monedas;
        self.categorias = datos.categorias;
        self.cuentas = datos.cuentas;
        self.movimientos = datos.movimientos;
        self.presupuestos = datos.presupuestos;
        self.ultimo_error = None;
    }

    fn cargar_datos(&mut self) -> Result<(), ErrorFinanzas> {
        let datos = Self::cargar_desde(self.db()?)?;
        self.aplicar_datos(datos);
        Ok(())
    }

    pub(super) fn ejecutar_mutacion<T>(
        &mut self,
        cx: &mut Context<Self>,
        operacion: impl FnOnce(&BaseDatosSqlite) -> Result<T, ErrorFinanzas>,
    ) -> Result<T, ErrorFinanzas> {
        let resultado = operacion(self.db()?)?;
        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(resultado)
    }

    pub(super) fn ejecutar_transaccion<T>(
        &mut self,
        cx: &mut Context<Self>,
        operacion: impl FnOnce(&BaseDatosSqlite) -> Result<T, ErrorFinanzas>,
    ) -> Result<T, ErrorFinanzas> {
        self.ejecutar_mutacion(cx, |db| db.ejecutar_en_transaccion(|| operacion(db)))
    }
}
