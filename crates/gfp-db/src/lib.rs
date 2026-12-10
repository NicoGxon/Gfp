use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gfp_dominio::errores::ErrorFinanzas;
use rusqlite::Connection;

pub mod esquema;
pub mod mapeo;
pub mod repositorios;

use repositorios::{
    SqliteRepoCategorias, SqliteRepoCuentas, SqliteRepoMonedas, SqliteRepoMovimientos,
};

pub struct BaseDatosSqlite {
    conn: Rc<RefCell<Connection>>,
}

impl BaseDatosSqlite {
    pub fn abrir(ruta: impl AsRef<Path>) -> Result<Self, ErrorFinanzas> {
        let conn = Connection::open(ruta)
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;
        esquema::inicializar_esquema(&conn)?;
        Ok(Self {
            conn: Rc::new(RefCell::new(conn)),
        })
    }

    pub fn en_memoria() -> Result<Self, ErrorFinanzas> {
        let conn = Connection::open_in_memory()
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;
        esquema::inicializar_esquema(&conn)?;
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

    pub fn ejecutar_en_transaccion<T, F>(&self, f: F) -> Result<T, ErrorFinanzas>
    where
        F: FnOnce() -> Result<T, ErrorFinanzas>,
    {
        self.conn
            .borrow()
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;

        match f() {
            Ok(valor) => {
                self.conn
                    .borrow()
                    .execute_batch("COMMIT;")
                    .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;
                Ok(valor)
            }
            Err(err) => {
                let _ = self.conn.borrow().execute_batch("ROLLBACK;");
                Err(err)
            }
        }
    }
}
