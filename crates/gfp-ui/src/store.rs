use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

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

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStoreEvent {
    Actualizado,
    BaseDatosCambiada,
}

struct DatosCargados {
    monedas: Vec<Moneda>,
    categorias: Vec<Categoria>,
    cuentas: Vec<Cuenta>,
    movimientos: Vec<Movimiento>,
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
            ultimo_error: None,
        };
        store.cargar_datos()?;
        Ok(store)
    }

    fn db(&self) -> Result<&BaseDatosSqlite, ErrorFinanzas> {
        self.db.as_ref().ok_or_else(|| {
            ErrorFinanzas::Persistencia(
                "No hay una conexión activa a la base de datos. Selecciona otra base o reinicia GFP."
                    .into(),
            )
        })
    }

    fn cargar_desde(db: &BaseDatosSqlite) -> Result<DatosCargados, ErrorFinanzas> {
        let repo_monedas = db.monedas();
        let repo_categorias = db.categorias();
        let repo_cuentas = db.cuentas();
        let repo_movimientos = db.movimientos();

        Ok(DatosCargados {
            monedas: ServicioMonedas::listar(&repo_monedas)?,
            categorias: ServicioCategorias::listar(&repo_categorias)?,
            cuentas: ServicioCuentas::listar(&repo_cuentas)?,
            movimientos: ServicioMovimientos::listar(&repo_movimientos)?,
        })
    }

    fn aplicar_datos(&mut self, datos: DatosCargados) {
        self.monedas = datos.monedas;
        self.categorias = datos.categorias;
        self.cuentas = datos.cuentas;
        self.movimientos = datos.movimientos;
        self.ultimo_error = None;
    }

    fn cargar_datos(&mut self) -> Result<(), ErrorFinanzas> {
        let datos = Self::cargar_desde(self.db()?)?;
        self.aplicar_datos(datos);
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

    pub fn es_base_datos_activa(&self, ruta: &Path) -> bool {
        DirectorioApp::misma_ruta(Path::new(&self.ruta_db), ruta)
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

    // ============================================================
    // GESTIÓN DE BASES DE DATOS
    // ============================================================

    /// Crea una nueva base de datos en `databases/`, la inicializa y la activa de inmediato.
    pub fn crear_base_datos(
        &mut self,
        nombre: &str,
        cx: &mut Context<Self>,
    ) -> Result<PathBuf, String> {
        let ruta = self.directorio.validar_ruta_database(nombre)?;
        if ruta.exists() {
            let archivo = ruta.file_name().unwrap_or_default().to_string_lossy();
            return Err(format!("Ya existe una base de datos llamada '{archivo}'."));
        }

        let nueva_db = BaseDatosSqlite::crear(&ruta)
            .map_err(|err| format!("No se pudo crear la base de datos: {err}"))?;
        let datos = match Self::cargar_desde(&nueva_db) {
            Ok(datos) => datos,
            Err(err) => {
                drop(nueva_db);
                let _ = self.directorio.eliminar_database(&ruta);
                return Err(format!("No se pudo inicializar la base de datos: {err}"));
            }
        };

        let nombre_cfg = self.directorio.nombre_database_para_config(&ruta);
        if let Err(err) = self
            .config
            .guardar_base_datos_activa(&self.directorio, Some(nombre_cfg))
        {
            drop(nueva_db);
            let _ = self.directorio.eliminar_database(&ruta);
            return Err(err);
        }

        self.db = Some(nueva_db);
        self.ruta_db = ruta.to_string_lossy().into_owned();
        self.aplicar_datos(datos);

        cx.emit(AppStoreEvent::BaseDatosCambiada);
        cx.notify();
        Ok(ruta)
    }

    /// Cambia la base de datos activa por otra existente y persiste la selección en `config.toml`.
    pub fn cambiar_base_datos(
        &mut self,
        ruta: PathBuf,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.es_base_datos_activa(&ruta) && self.db.is_some() {
            return Ok(());
        }
        if !ruta.is_file() {
            return Err("El archivo de base de datos seleccionado no existe.".into());
        }

        let nueva_db = BaseDatosSqlite::abrir_existente(&ruta)
            .map_err(|err| format!("No se pudo abrir la base de datos: {err}"))?;
        let datos = Self::cargar_desde(&nueva_db)
            .map_err(|err| format!("No se pudieron leer los datos de la base de datos: {err}"))?;

        let nombre_cfg = self.directorio.nombre_database_para_config(&ruta);
        self.config
            .guardar_base_datos_activa(&self.directorio, Some(nombre_cfg))?;

        self.db = Some(nueva_db);
        self.ruta_db = ruta.to_string_lossy().into_owned();
        self.aplicar_datos(datos);

        cx.emit(AppStoreEvent::BaseDatosCambiada);
        cx.notify();
        Ok(())
    }

    /// Renombra una base de datos gestionada (incluso si es la base de datos activa).
    pub fn renombrar_base_datos(
        &mut self,
        origen: &Path,
        nuevo_nombre: &str,
        cx: &mut Context<Self>,
    ) -> Result<PathBuf, String> {
        if !self.es_base_datos_activa(origen) {
            let destino = self.directorio.renombrar_database(origen, nuevo_nombre)?;
            cx.emit(AppStoreEvent::Actualizado);
            cx.notify();
            return Ok(destino);
        }

        if !self.directorio.es_database_gestionada(origen) {
            return Err(
                "Solo se pueden renombrar bases de datos ubicadas en la carpeta de GFP.".into(),
            );
        }
        if !origen.is_file() {
            return Err("La base de datos activa ya no existe en disco.".into());
        }
        let destino_previsto = self.directorio.validar_ruta_database(nuevo_nombre)?;
        if DirectorioApp::misma_ruta(origen, &destino_previsto) {
            return Err("El nuevo nombre es igual al actual.".into());
        }

        // Cerramos la conexión activa antes de mover los archivos en disco sin sustituirla
        // por una conexión temporal en memoria.
        drop(self.db.take());

        let destino = match self.directorio.renombrar_database(origen, nuevo_nombre) {
            Ok(destino) => destino,
            Err(err) => {
                self.intentar_reconectar(origen);
                return Err(err);
            }
        };

        let reabierta = match BaseDatosSqlite::abrir_existente(&destino) {
            Ok(db) => db,
            Err(err) => {
                let _ = DirectorioApp::mover_archivos_database(&destino, origen);
                self.intentar_reconectar(origen);
                return Err(format!("No se pudo reabrir la base renombrada: {err}"));
            }
        };

        let nombre_cfg = self.directorio.nombre_database_para_config(&destino);
        if let Err(err) = self
            .config
            .guardar_base_datos_activa(&self.directorio, Some(nombre_cfg))
        {
            drop(reabierta);
            let _ = DirectorioApp::mover_archivos_database(&destino, origen);
            self.intentar_reconectar(origen);
            return Err(err);
        }

        self.db = Some(reabierta);
        self.ruta_db = destino.to_string_lossy().into_owned();
        self.ultimo_error = None;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(destino)
    }

    fn intentar_reconectar(&mut self, ruta: &Path) {
        match BaseDatosSqlite::abrir_existente(ruta) {
            Ok(restaurada) => {
                self.db = Some(restaurada);
            }
            Err(err) => {
                self.db = None;
                self.ultimo_error = Some(format!(
                    "No se pudo restaurar la conexión con '{}': {err}",
                    ruta.display()
                ));
            }
        }
    }

    /// Crea una copia de respaldo consistente de una base de datos mediante `VACUUM INTO`.
    pub fn respaldar_base_datos(
        &mut self,
        origen: &Path,
        nombre_respaldo: &str,
        cx: &mut Context<Self>,
    ) -> Result<PathBuf, String> {
        let destino = self.directorio.validar_ruta_database(nombre_respaldo)?;
        if destino.exists() {
            let archivo = destino.file_name().unwrap_or_default().to_string_lossy();
            return Err(format!("Ya existe una base de datos llamada '{archivo}'."));
        }
        if !origen.is_file() {
            return Err("La base de datos de origen no existe.".into());
        }

        let resultado = if self.es_base_datos_activa(origen) {
            self.db()
                .map_err(|err| err.to_string())?
                .respaldar(&destino)
        } else {
            BaseDatosSqlite::respaldar_archivo(origen, &destino)
        };

        if let Err(err) = resultado {
            let _ = fs::remove_file(&destino);
            return Err(format!("No se pudo crear el respaldo: {err}"));
        }

        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(destino)
    }

    /// Elimina una base de datos inactiva dentro de `databases/`.
    pub fn eliminar_base_datos(
        &mut self,
        ruta: &Path,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.es_base_datos_activa(ruta) {
            return Err(
                "No puedes eliminar la base de datos activa. Cambia primero a otra base de datos."
                    .into(),
            );
        }
        self.directorio.eliminar_database(ruta)?;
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
        let mut repo = self.db()?.categorias();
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
        let mut repo = self.db()?.categorias();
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
        let db = self.db()?;
        let mut repo_cat = db.categorias();
        let repo_mov = db.movimientos();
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
        let mut repo = self.db()?.monedas();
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
        let db = self.db()?;
        let mut repo_mon = db.monedas();
        let repo_cta = db.cuentas();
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
        let db = self.db()?;
        let mut repo_mon = db.monedas();
        let repo_cta = db.cuentas();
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
        let db = self.db()?;
        let mut repo_cta = db.cuentas();
        let repo_mon = db.monedas();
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
        let mut repo_cta = self.db()?.cuentas();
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
        let mut repo_cta = self.db()?.cuentas();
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
        let db = self.db()?;
        let mut repo_cta = db.cuentas();
        let repo_cat = db.categorias();
        let mut repo_mov = db.movimientos();

        let registrado = db.ejecutar_en_transaccion(|| {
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
        let db = self.db()?;
        let mut repo_cta = db.cuentas();
        let repo_cat = db.categorias();
        let mut repo_mov = db.movimientos();

        let actualizado = db.ejecutar_en_transaccion(|| {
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
        let db = self.db()?;
        let mut repo_cta = db.cuentas();
        let mut repo_mov = db.movimientos();

        let eliminado = db.ejecutar_en_transaccion(|| {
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
        let db = self.db()?;
        let mut repo_cta = db.cuentas();
        let mut repo_mov = db.movimientos();

        let resultado = db.ejecutar_en_transaccion(|| {
            ServicioTransferencias::transferir(&mut repo_cta, &mut repo_mov, solicitud)
        })?;

        self.cargar_datos()?;
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(resultado)
    }
}
