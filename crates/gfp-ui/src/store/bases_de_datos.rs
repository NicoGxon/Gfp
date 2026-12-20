use std::fs;
use std::path::{Path, PathBuf};

use gfp_config::DirectorioApp;
use gfp_db::BaseDatosSqlite;
use gpui_kit::Context;

use super::{AppStore, AppStoreEvent};

/// Extrae un nombre legible de la base de datos a partir de su ruta.
/// Omite la carpeta y la extensión `.db` (insensible a mayúsculas).
pub fn nombre_base_datos(ruta: &str) -> String {
    let limpio = ruta.trim();
    if limpio.is_empty() {
        return String::new();
    }
    if limpio.eq_ignore_ascii_case(":memory:") {
        return "Memoria".to_owned();
    }

    let path = Path::new(limpio);
    let tiene_ext_db = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("db"));
    let segmento = if tiene_ext_db {
        path.file_stem()
    } else {
        path.file_name()
    };

    segmento
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| limpio.to_owned())
}

impl AppStore {
    pub fn ruta_db(&self) -> &str {
        &self.ruta_db
    }

    pub fn nombre_db(&self) -> String {
        nombre_base_datos(&self.ruta_db)
    }

    pub fn es_base_datos_activa(&self, ruta: &Path) -> bool {
        DirectorioApp::misma_ruta(Path::new(&self.ruta_db), ruta)
    }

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

        let nueva_db = BaseDatosSqlite::crear(&ruta).map_err(|err| {
            tracing::error!(ruta = %ruta.display(), error = %err, "No se pudo crear la base de datos");
            format!("No se pudo crear la base de datos: {err}")
        })?;
        let datos = match Self::cargar_desde(&nueva_db) {
            Ok(datos) => datos,
            Err(err) => {
                tracing::error!(
                    ruta = %ruta.display(),
                    error = %err,
                    "No se pudo inicializar la nueva base de datos; revirtiendo archivo"
                );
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
            tracing::error!(
                ruta = %ruta.display(),
                error = %err,
                "No se pudo guardar la nueva base de datos activa en config.toml; revirtiendo"
            );
            drop(nueva_db);
            let _ = self.directorio.eliminar_database(&ruta);
            return Err(err);
        }

        self.db = Some(nueva_db);
        self.ruta_db = ruta.to_string_lossy().into_owned();
        self.aplicar_datos(datos);

        tracing::info!(ruta = %ruta.display(), "Base de datos creada y activada");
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

        let nueva_db = BaseDatosSqlite::abrir_existente(&ruta).map_err(|err| {
            tracing::warn!(ruta = %ruta.display(), error = %err, "No se pudo cambiar a la base de datos");
            format!("No se pudo abrir la base de datos: {err}")
        })?;
        let datos = Self::cargar_desde(&nueva_db).map_err(|err| {
            tracing::error!(
                ruta = %ruta.display(),
                error = %err,
                "No se pudieron leer los datos al cambiar de base de datos"
            );
            format!("No se pudieron leer los datos de la base de datos: {err}")
        })?;

        let nombre_cfg = self.directorio.nombre_database_para_config(&ruta);
        if let Err(err) = self
            .config
            .guardar_base_datos_activa(&self.directorio, Some(nombre_cfg))
        {
            tracing::error!(
                ruta = %ruta.display(),
                error = %err,
                "No se pudo persistir el cambio de base de datos en config.toml"
            );
            return Err(err);
        }

        let cuentas = datos.cuentas.len();
        let movimientos = datos.movimientos.len();
        self.db = Some(nueva_db);
        self.ruta_db = ruta.to_string_lossy().into_owned();
        self.aplicar_datos(datos);

        tracing::info!(
            ruta = %ruta.display(),
            cuentas,
            movimientos,
            "Base de datos activa cambiada"
        );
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
            let destino = self
                .directorio
                .renombrar_database(origen, nuevo_nombre)
                .map_err(|err| {
                    tracing::error!(
                        origen = %origen.display(),
                        error = %err,
                        "No se pudo renombrar la base de datos inactiva"
                    );
                    err
                })?;
            tracing::info!(
                origen = %origen.display(),
                destino = %destino.display(),
                activa = false,
                "Base de datos renombrada"
            );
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
                tracing::error!(
                    origen = %origen.display(),
                    error = %err,
                    "No se pudo renombrar la base de datos activa"
                );
                self.intentar_reconectar(origen);
                return Err(err);
            }
        };

        let reabierta = match BaseDatosSqlite::abrir_existente(&destino) {
            Ok(db) => db,
            Err(err) => {
                tracing::error!(
                    origen = %origen.display(),
                    destino = %destino.display(),
                    error = %err,
                    "No se pudo reabrir la base de datos renombrada; revirtiendo"
                );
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
            tracing::error!(
                origen = %origen.display(),
                destino = %destino.display(),
                error = %err,
                "No se pudo persistir el nuevo nombre en config.toml; revirtiendo"
            );
            drop(reabierta);
            let _ = DirectorioApp::mover_archivos_database(&destino, origen);
            self.intentar_reconectar(origen);
            return Err(err);
        }

        self.db = Some(reabierta);
        self.ruta_db = destino.to_string_lossy().into_owned();
        self.ultimo_error = None;
        tracing::info!(
            origen = %origen.display(),
            destino = %destino.display(),
            activa = true,
            "Base de datos activa renombrada"
        );
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(destino)
    }

    fn intentar_reconectar(&mut self, ruta: &Path) {
        match BaseDatosSqlite::abrir_existente(ruta) {
            Ok(restaurada) => {
                tracing::info!(ruta = %ruta.display(), "Conexión con base de datos restaurada");
                self.db = Some(restaurada);
            }
            Err(err) => {
                tracing::error!(
                    ruta = %ruta.display(),
                    error = %err,
                    "No se pudo restaurar la conexión con la base de datos"
                );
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
            tracing::error!(
                origen = %origen.display(),
                destino = %destino.display(),
                error = %err,
                "No se pudo crear el respaldo de base de datos"
            );
            let _ = fs::remove_file(&destino);
            return Err(format!("No se pudo crear el respaldo: {err}"));
        }

        tracing::info!(
            origen = %origen.display(),
            destino = %destino.display(),
            "Respaldo de base de datos creado"
        );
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
            tracing::warn!(
                ruta = %ruta.display(),
                "Se rechazó eliminar la base de datos activa"
            );
            return Err(
                "No puedes eliminar la base de datos activa. Cambia primero a otra base de datos."
                    .into(),
            );
        }
        if let Err(err) = self.directorio.eliminar_database(ruta) {
            tracing::error!(
                ruta = %ruta.display(),
                error = %err,
                "No se pudo eliminar la base de datos"
            );
            return Err(err);
        }
        tracing::info!(ruta = %ruta.display(), "Base de datos eliminada");
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::nombre_base_datos;

    #[test]
    fn nombre_base_datos_extrae_nombre_legible_para_cada_caso() {
        assert_eq!(
            nombre_base_datos("/home/user/.local/share/gfp/databases/principal.db"),
            "principal"
        );
        assert_eq!(
            nombre_base_datos(".gfp-dev/databases/negocio.DB"),
            "negocio"
        );
        assert_eq!(nombre_base_datos("personal.db"), "personal");
        assert_eq!(
            nombre_base_datos("/tmp/finanzas.sqlite"),
            "finanzas.sqlite"
        );
        assert_eq!(nombre_base_datos(":memory:"), "Memoria");
        assert_eq!(nombre_base_datos(":MEMORY:"), "Memoria");
        assert_eq!(nombre_base_datos("   "), "");
        assert_eq!(nombre_base_datos(""), "");
    }
}
