use std::cell::RefCell;
use std::fs::{self, OpenOptions};
use std::path::Path;
use std::rc::Rc;

use gfp_dominio::errores::ErrorFinanzas;
use rusqlite::{Connection, OpenFlags};

pub mod esquema;
pub mod mapeo;
pub mod repositorios;

use repositorios::{
    SqliteRepoCategorias, SqliteRepoCuentas, SqliteRepoMonedas, SqliteRepoMovimientos,
    SqliteRepoPresupuestos,
};

pub struct BaseDatosSqlite {
    conn: Rc<RefCell<Connection>>,
}

impl BaseDatosSqlite {
    /// Abre una base de datos (creándola si no existe) e inicializa el esquema GFP.
    pub fn abrir(ruta: impl AsRef<Path>) -> Result<Self, ErrorFinanzas> {
        let ruta = ruta.as_ref();
        let conn = Connection::open(ruta).map_err(|err| {
            tracing::error!(ruta = %ruta.display(), error = %err, "Error al abrir SQLite");
            ErrorFinanzas::Persistencia(err.to_string())
        })?;
        esquema::inicializar_esquema(&conn)?;
        tracing::info!(ruta = %ruta.display(), "Base de datos SQLite abierta");
        Ok(Self {
            conn: Rc::new(RefCell::new(conn)),
        })
    }

    /// Crea una base de datos nueva de forma exclusiva (falla si ya existe) e inicializa su esquema.
    pub fn crear(ruta: impl AsRef<Path>) -> Result<Self, ErrorFinanzas> {
        let ruta = ruta.as_ref();
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(ruta)
            .map_err(|err| {
                tracing::warn!(
                    ruta = %ruta.display(),
                    error = %err,
                    "No se pudo crear el archivo de base de datos"
                );
                ErrorFinanzas::Persistencia(err.to_string())
            })?;

        let resultado = (|| {
            let conn = Connection::open_with_flags(
                ruta,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .map_err(|err| {
                tracing::error!(ruta = %ruta.display(), error = %err, "Error al abrir SQLite recién creada");
                ErrorFinanzas::Persistencia(err.to_string())
            })?;
            esquema::inicializar_esquema(&conn)?;
            Ok(Self {
                conn: Rc::new(RefCell::new(conn)),
            })
        })();

        match &resultado {
            Ok(_) => {
                tracing::info!(ruta = %ruta.display(), "Base de datos SQLite creada");
            }
            Err(err) => {
                tracing::error!(
                    ruta = %ruta.display(),
                    error = %err,
                    "Falló la inicialización de la nueva base de datos; eliminando archivo parcial"
                );
                if let Err(rm_err) = fs::remove_file(ruta) {
                    tracing::warn!(
                        ruta = %ruta.display(),
                        error = %rm_err,
                        "No se pudo eliminar el archivo parcial tras fallo de creación"
                    );
                }
            }
        }
        resultado
    }

    /// Abre una base de datos GFP ya existente sin crear archivos ni modificar esquemas incompatibles.
    pub fn abrir_existente(ruta: impl AsRef<Path>) -> Result<Self, ErrorFinanzas> {
        let ruta = ruta.as_ref();
        let conn = Connection::open_with_flags(
            ruta,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|err| {
            tracing::warn!(
                ruta = %ruta.display(),
                error = %err,
                "No se pudo abrir la base de datos existente"
            );
            ErrorFinanzas::Persistencia(err.to_string())
        })?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|err| {
                tracing::error!(
                    ruta = %ruta.display(),
                    error = %err,
                    "No se pudo activar PRAGMA foreign_keys"
                );
                ErrorFinanzas::Persistencia(err.to_string())
            })?;
        esquema::validar_esquema(&conn)?;
        tracing::info!(ruta = %ruta.display(), "Base de datos SQLite existente abierta");
        Ok(Self {
            conn: Rc::new(RefCell::new(conn)),
        })
    }

    pub fn en_memoria() -> Result<Self, ErrorFinanzas> {
        let conn = Connection::open_in_memory().map_err(|err| {
            tracing::error!(error = %err, "Error al abrir SQLite en memoria");
            ErrorFinanzas::Persistencia(err.to_string())
        })?;
        esquema::inicializar_esquema(&conn)?;
        tracing::debug!("Base de datos SQLite en memoria abierta");
        Ok(Self {
            conn: Rc::new(RefCell::new(conn)),
        })
    }

    pub fn monedas(&self) -> SqliteRepoMonedas {
        SqliteRepoMonedas::nuevo(Rc::clone(&self.conn))
    }

    pub fn categorias(&self) -> SqliteRepoCategorias {
        SqliteRepoCategorias::nuevo(Rc::clone(&self.conn))
    }

    pub fn cuentas(&self) -> SqliteRepoCuentas {
        SqliteRepoCuentas::nuevo(Rc::clone(&self.conn))
    }

    pub fn movimientos(&self) -> SqliteRepoMovimientos {
        SqliteRepoMovimientos::nuevo(Rc::clone(&self.conn))
    }

    pub fn presupuestos(&self) -> SqliteRepoPresupuestos {
        SqliteRepoPresupuestos::nuevo(Rc::clone(&self.conn))
    }

    /// Crea un respaldo consistente e independiente de la base de datos mediante `VACUUM INTO`.
    pub fn respaldar(&self, destino: impl AsRef<Path>) -> Result<(), ErrorFinanzas> {
        let destino = destino.as_ref();
        respaldar_conexion(&self.conn.borrow(), destino)?;
        tracing::info!(destino = %destino.display(), "Respaldo de base de datos activa completado");
        Ok(())
    }

    /// Respalda un archivo SQLite inactivo abriéndolo en modo solo lectura (sin alterar su esquema).
    pub fn respaldar_archivo(
        origen: impl AsRef<Path>,
        destino: impl AsRef<Path>,
    ) -> Result<(), ErrorFinanzas> {
        let origen = origen.as_ref();
        let destino = destino.as_ref();
        let conn = Connection::open_with_flags(
            origen,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|err| {
            tracing::error!(
                origen = %origen.display(),
                error = %err,
                "No se pudo abrir la base de datos de origen para respaldo"
            );
            ErrorFinanzas::Persistencia(err.to_string())
        })?;
        respaldar_conexion(&conn, destino)?;
        tracing::info!(
            origen = %origen.display(),
            destino = %destino.display(),
            "Respaldo de archivo SQLite completado"
        );
        Ok(())
    }

    pub fn ejecutar_en_transaccion<T, F>(&self, f: F) -> Result<T, ErrorFinanzas>
    where
        F: FnOnce() -> Result<T, ErrorFinanzas>,
    {
        self.conn
            .borrow()
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|err| {
                tracing::error!(error = %err, "Error al iniciar transacción SQLite");
                ErrorFinanzas::Persistencia(err.to_string())
            })?;

        match f() {
            Ok(valor) => {
                self.conn
                    .borrow()
                    .execute_batch("COMMIT;")
                    .map_err(|err| {
                        tracing::error!(error = %err, "Error al confirmar transacción SQLite");
                        ErrorFinanzas::Persistencia(err.to_string())
                    })?;
                tracing::trace!("Transacción SQLite confirmada");
                Ok(valor)
            }
            Err(err) => {
                tracing::debug!(error = %err, "Revirtiendo transacción SQLite");
                if let Err(rb_err) = self.conn.borrow().execute_batch("ROLLBACK;") {
                    tracing::error!(
                        error = %rb_err,
                        "Error al ejecutar ROLLBACK en transacción SQLite"
                    );
                }
                Err(err)
            }
        }
    }
}

fn respaldar_conexion(conn: &Connection, destino: &Path) -> Result<(), ErrorFinanzas> {
    let ruta = destino.to_str().ok_or_else(|| {
        tracing::error!(
            destino = %destino.display(),
            "La ruta de destino del respaldo no es UTF-8 válida"
        );
        ErrorFinanzas::Persistencia("La ruta de destino del respaldo no es UTF-8 válida.".into())
    })?;
    conn.execute("VACUUM INTO ?1", [ruta]).map_err(|err| {
        tracing::error!(
            destino = %destino.display(),
            error = %err,
            "Error al ejecutar VACUUM INTO"
        );
        ErrorFinanzas::Persistencia(err.to_string())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gfp_dominio::entidades::Moneda;
    use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
    use tempfile::tempdir;

    #[test]
    fn respaldar_crea_copia_completa_e_independiente() {
        let dir = tempdir().expect("Debe crear carpeta temporal");
        let origen_ruta = dir.path().join("origen.db");
        let destino_ruta = dir.path().join("respaldo.db");

        let origen = BaseDatosSqlite::crear(&origen_ruta).unwrap();
        let mut repo = origen.monedas();
        ServicioMonedas::crear(
            &mut repo,
            Moneda {
                codigo: "COP".into(),
                decimales: 0,
            },
        )
        .unwrap();

        origen.respaldar(&destino_ruta).unwrap();
        assert!(destino_ruta.is_file());

        // No sobrescribe un archivo ya existente.
        assert!(origen.respaldar(&destino_ruta).is_err());

        let copia = BaseDatosSqlite::abrir_existente(&destino_ruta).unwrap();
        let monedas = ServicioMonedas::listar(&copia.monedas()).unwrap();
        assert_eq!(monedas.len(), 1);
        assert_eq!(monedas[0].codigo, "COP");
    }

    #[test]
    fn crear_no_sobrescribe_ni_abrir_existente_crea_archivos() {
        let dir = tempdir().expect("Debe crear carpeta temporal");
        let existente = dir.path().join("existente.db");
        fs::write(&existente, b"contenido").unwrap();
        assert!(BaseDatosSqlite::crear(&existente).is_err());
        assert_eq!(fs::read(&existente).unwrap(), b"contenido");

        let ausente = dir.path().join("ausente.db");
        assert!(BaseDatosSqlite::abrir_existente(&ausente).is_err());
        assert!(!ausente.exists());
    }

    #[test]
    fn abrir_existente_rechaza_esquema_incompatible_sin_alterar_el_archivo() {
        let dir = tempdir().expect("Debe crear carpeta temporal");
        let incompatible = dir.path().join("incompatible.db");
        Connection::open(&incompatible)
            .unwrap()
            .execute_batch("CREATE TABLE monedas (nombre TEXT);")
            .unwrap();
        let antes = fs::read(&incompatible).unwrap();

        assert!(BaseDatosSqlite::abrir_existente(&incompatible).is_err());
        assert_eq!(fs::read(&incompatible).unwrap(), antes);
    }

    #[test]
    fn respaldar_archivo_copia_sin_modificar_origen() {
        let dir = tempdir().expect("Debe crear carpeta temporal");
        let origen = dir.path().join("externa.db");
        let destino = dir.path().join("copia.db");
        Connection::open(&origen)
            .unwrap()
            .execute_batch("CREATE TABLE ejemplo (id INTEGER PRIMARY KEY); INSERT INTO ejemplo VALUES (9);")
            .unwrap();
        let antes = fs::read(&origen).unwrap();

        BaseDatosSqlite::respaldar_archivo(&origen, &destino).unwrap();
        assert_eq!(fs::read(&origen).unwrap(), antes);

        let conn = Connection::open_with_flags(&destino, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let id: i64 = conn.query_row("SELECT id FROM ejemplo", [], |r| r.get(0)).unwrap();
        assert_eq!(id, 9);
    }
}
