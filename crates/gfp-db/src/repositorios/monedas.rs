use std::cell::RefCell;
use std::rc::Rc;

use gfp_dominio::entidades::Moneda;
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioMonedas;
use rusqlite::{Connection, OptionalExtension, params};

pub struct SqliteRepoMonedas {
    conn: Rc<RefCell<Connection>>,
}

impl SqliteRepoMonedas {
    pub(crate) fn nuevo(conn: Rc<RefCell<Connection>>) -> Self {
        Self { conn }
    }
}

fn error_persistencia(err: rusqlite::Error) -> ErrorFinanzas {
    ErrorFinanzas::Persistencia(err.to_string())
}

impl RepositorioMonedas for SqliteRepoMonedas {
    fn guardar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas> {
        self.conn
            .borrow()
            .execute(
                "INSERT INTO monedas (codigo, decimales) VALUES (?1, ?2)",
                params![moneda.codigo, moneda.decimales],
            )
            .map_err(error_persistencia)?;
        Ok(moneda)
    }

    fn obtener(&self, codigo: &str) -> Result<Option<Moneda>, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT codigo, decimales FROM monedas WHERE codigo = ?1",
                params![codigo],
                |row| {
                    Ok(Moneda {
                        codigo: row.get(0)?,
                        decimales: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(error_persistencia)
    }

    fn listar(&self) -> Result<Vec<Moneda>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare("SELECT codigo, decimales FROM monedas ORDER BY codigo")
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map([], |row| {
                Ok(Moneda {
                    codigo: row.get(0)?,
                    decimales: row.get(1)?,
                })
            })
            .map_err(error_persistencia)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(error_persistencia)
    }

    fn actualizar(&mut self, moneda: Moneda) -> Result<Moneda, ErrorFinanzas> {
        let filas = self
            .conn
            .borrow()
            .execute(
                "UPDATE monedas SET decimales = ?2 WHERE codigo = ?1",
                params![moneda.codigo, moneda.decimales],
            )
            .map_err(error_persistencia)?;

        if filas == 0 {
            return Err(ErrorFinanzas::MonedaNoEncontrada(moneda.codigo));
        }

        Ok(moneda)
    }

    fn eliminar(&mut self, codigo: &str) -> Result<Moneda, ErrorFinanzas> {
        let moneda = self
            .obtener(codigo)?
            .ok_or_else(|| ErrorFinanzas::MonedaNoEncontrada(codigo.to_string()))?;

        self.conn
            .borrow()
            .execute("DELETE FROM monedas WHERE codigo = ?1", params![codigo])
            .map_err(error_persistencia)?;

        Ok(moneda)
    }

    fn existe(&self, codigo: &str) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM monedas WHERE codigo = ?1)",
                params![codigo],
                |row| row.get(0),
            )
            .map_err(error_persistencia)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseDatosSqlite;
    use gfp_dominio::entidades::{NuevaCuenta, TipoCuenta};
    use gfp_dominio::repositorios::RepositorioCuentas;

    #[test]
    fn crud_orden_y_errores_no_encontrado() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let mut repo = db.monedas();

        assert!(repo.listar().unwrap().is_empty());
        assert!(!repo.existe("USD").unwrap());
        assert_eq!(repo.obtener("USD").unwrap(), None);

        let usd = repo
            .guardar(Moneda {
                codigo: "USD".into(),
                decimales: 2,
            })
            .unwrap();
        repo.guardar(Moneda {
            codigo: "EUR".into(),
            decimales: 2,
        })
        .unwrap();
        repo.guardar(Moneda {
            codigo: "JPY".into(),
            decimales: 0,
        })
        .unwrap();

        assert_eq!(repo.obtener("USD").unwrap(), Some(usd));
        assert!(repo.existe("USD").unwrap());
        let codigos: Vec<_> = repo.listar().unwrap().into_iter().map(|m| m.codigo).collect();
        assert_eq!(codigos, ["EUR", "JPY", "USD"]);

        let actualizada = repo
            .actualizar(Moneda {
                codigo: "EUR".into(),
                decimales: 4,
            })
            .unwrap();
        assert_eq!(actualizada.decimales, 4);
        assert_eq!(repo.obtener("EUR").unwrap().unwrap().decimales, 4);
        assert_eq!(
            repo.actualizar(Moneda {
                codigo: "NOEXISTE".into(),
                decimales: 2,
            }),
            Err(ErrorFinanzas::MonedaNoEncontrada("NOEXISTE".into()))
        );

        let eliminada = repo.eliminar("EUR").unwrap();
        assert_eq!(eliminada.codigo, "EUR");
        assert!(!repo.existe("EUR").unwrap());
        assert_eq!(
            repo.eliminar("EUR"),
            Err(ErrorFinanzas::MonedaNoEncontrada("EUR".into()))
        );
    }

    #[test]
    fn restriccion_fk_impide_eliminar_moneda_en_uso() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let mut repo_monedas = db.monedas();
        let mut repo_cuentas = db.cuentas();

        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        repo_monedas.guardar(usd.clone()).unwrap();
        repo_cuentas
            .guardar(NuevaCuenta {
                nombre: "Banco".into(),
                tipo: TipoCuenta::Banco,
                moneda: usd,
                saldo: 10_000,
            })
            .unwrap();

        assert!(matches!(
            repo_monedas.eliminar("USD"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }
}
