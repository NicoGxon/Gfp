use std::cell::RefCell;
use std::rc::Rc;

use gfp_dominio::entidades::{Cuenta, CuentaId, Moneda, NuevaCuenta};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioCuentas;
use rusqlite::{Connection, OptionalExtension, params};

use crate::mapeo::{str_a_tipo_cuenta, tipo_cuenta_a_str};

pub struct SqliteRepoCuentas {
    conn: Rc<RefCell<Connection>>,
}

impl SqliteRepoCuentas {
    pub(crate) fn nuevo(conn: Rc<RefCell<Connection>>) -> Self {
        Self { conn }
    }
}

fn error_persistencia(err: rusqlite::Error) -> ErrorFinanzas {
    ErrorFinanzas::Persistencia(err.to_string())
}

type FilaCuenta = (i64, String, String, String, u8, i64);

fn fila_a_cuenta(fila: FilaCuenta) -> Result<Cuenta, ErrorFinanzas> {
    let (id, nombre, tipo_txt, moneda_codigo, decimales, saldo) = fila;
    Ok(Cuenta {
        id: CuentaId(id),
        nombre,
        tipo: str_a_tipo_cuenta(&tipo_txt)?,
        moneda: Moneda {
            codigo: moneda_codigo,
            decimales,
        },
        saldo,
    })
}

impl RepositorioCuentas for SqliteRepoCuentas {
    fn guardar(&mut self, nueva: NuevaCuenta) -> Result<Cuenta, ErrorFinanzas> {
        let tipo_txt = tipo_cuenta_a_str(&nueva.tipo);
        let conn = self.conn.borrow();
        conn.execute(
            "INSERT INTO cuentas (nombre, tipo, moneda_codigo, saldo) VALUES (?1, ?2, ?3, ?4)",
            params![nueva.nombre, tipo_txt, nueva.moneda.codigo, nueva.saldo],
        )
        .map_err(error_persistencia)?;

        let id = CuentaId(conn.last_insert_rowid());
        Ok(Cuenta {
            id,
            nombre: nueva.nombre,
            tipo: nueva.tipo,
            moneda: nueva.moneda,
            saldo: nueva.saldo,
        })
    }

    fn obtener(&self, id: CuentaId) -> Result<Option<Cuenta>, ErrorFinanzas> {
        let fila: Option<FilaCuenta> = self
            .conn
            .borrow()
            .query_row(
                "SELECT c.id, c.nombre, c.tipo, m.codigo, m.decimales, c.saldo
                 FROM cuentas c
                 INNER JOIN monedas m ON m.codigo = c.moneda_codigo
                 WHERE c.id = ?1",
                params![id.0],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(fila_a_cuenta).transpose()
    }

    fn listar(&self) -> Result<Vec<Cuenta>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare(
                "SELECT c.id, c.nombre, c.tipo, m.codigo, m.decimales, c.saldo
                 FROM cuentas c
                 INNER JOIN monedas m ON m.codigo = c.moneda_codigo
                 ORDER BY c.id",
            )
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_cuenta(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
    }

    fn actualizar(&mut self, cuenta: Cuenta) -> Result<Cuenta, ErrorFinanzas> {
        let tipo_txt = tipo_cuenta_a_str(&cuenta.tipo);
        let filas = self
            .conn
            .borrow()
            .execute(
                "UPDATE cuentas SET nombre = ?2, tipo = ?3, moneda_codigo = ?4, saldo = ?5 WHERE id = ?1",
                params![
                    cuenta.id.0,
                    cuenta.nombre,
                    tipo_txt,
                    cuenta.moneda.codigo,
                    cuenta.saldo
                ],
            )
            .map_err(error_persistencia)?;

        if filas == 0 {
            return Err(ErrorFinanzas::CuentaNoEncontrada(cuenta.id));
        }

        Ok(cuenta)
    }

    fn eliminar(&mut self, id: CuentaId) -> Result<Cuenta, ErrorFinanzas> {
        let cuenta = self
            .obtener(id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(id))?;

        self.conn
            .borrow()
            .execute("DELETE FROM cuentas WHERE id = ?1", params![id.0])
            .map_err(error_persistencia)?;

        Ok(cuenta)
    }

    fn existe(&self, id: CuentaId) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM cuentas WHERE id = ?1)",
                params![id.0],
                |row| row.get(0),
            )
            .map_err(error_persistencia)
    }

    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM cuentas WHERE moneda_codigo = ?1)",
                params![codigo_moneda],
                |row| row.get(0),
            )
            .map_err(error_persistencia)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseDatosSqlite;
    use gfp_dominio::entidades::TipoCuenta;
    use gfp_dominio::repositorios::RepositorioMonedas;

    fn crear_moneda_usd(db: &BaseDatosSqlite) -> Moneda {
        let usd = Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        };
        db.monedas().guardar(usd.clone()).unwrap();
        usd
    }

    #[test]
    fn guardar_obtener_y_existe_cuenta() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let usd = crear_moneda_usd(&db);
        let mut repo = db.cuentas();

        let guardada = repo
            .guardar(NuevaCuenta {
                nombre: "Cuenta Nómina".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd,
                saldo: 50_000,
            })
            .expect("Debe guardar la cuenta");
        assert!(guardada.id.0 > 0);
        assert!(repo.existe(guardada.id).unwrap());
        assert!(!repo.existe(CuentaId(999)).unwrap());
        assert_eq!(repo.obtener(guardada.id).unwrap(), Some(guardada));
        assert_eq!(repo.obtener(CuentaId(999)).unwrap(), None);
    }

    #[test]
    fn listar_actualizar_y_eliminar_cuenta() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let usd = crear_moneda_usd(&db);
        let mut repo = db.cuentas();

        let cta1 = repo
            .guardar(NuevaCuenta {
                nombre: "Banco".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 10_000,
            })
            .unwrap();
        let cta2 = repo
            .guardar(NuevaCuenta {
                nombre: "Efectivo".to_string(),
                tipo: TipoCuenta::Efectivo,
                moneda: usd.clone(),
                saldo: 2_500,
            })
            .unwrap();

        assert_eq!(repo.listar().unwrap().len(), 2);

        let actualizada = repo
            .actualizar(Cuenta {
                id: cta1.id,
                nombre: "Banco Renombrado".to_string(),
                tipo: TipoCuenta::Inversion,
                moneda: usd,
                saldo: 99_000,
            })
            .expect("Debe actualizar la cuenta");
        assert_eq!(actualizada.nombre, "Banco Renombrado");
        assert_eq!(actualizada.tipo, TipoCuenta::Inversion);
        assert_eq!(actualizada.saldo, 99_000);

        let eliminada = repo.eliminar(cta2.id).expect("Debe eliminar la cuenta");
        assert_eq!(eliminada.id, cta2.id);
        assert_eq!(repo.listar().unwrap().len(), 1);
    }

    #[test]
    fn existe_con_moneda_detecta_uso() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let usd = crear_moneda_usd(&db);
        let mut repo = db.cuentas();

        assert!(!repo.existe_con_moneda("USD").unwrap());

        repo.guardar(NuevaCuenta {
            nombre: "Banco".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: usd,
            saldo: 0,
        })
        .unwrap();

        assert!(repo.existe_con_moneda("USD").unwrap());
        assert!(!repo.existe_con_moneda("EUR").unwrap());
    }

    #[test]
    fn restriccion_fk_impide_guardar_cuenta_con_moneda_inexistente() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let mut repo = db.cuentas();

        let resultado = repo.guardar(NuevaCuenta {
            nombre: "Inválida".to_string(),
            tipo: TipoCuenta::Efectivo,
            moneda: Moneda {
                codigo: "NOEXISTE".to_string(),
                decimales: 2,
            },
            saldo: 0,
        });

        assert!(
            matches!(resultado, Err(ErrorFinanzas::Persistencia(_))),
            "La restricción FOREIGN KEY de SQLite debe rechazar una cuenta con moneda inexistente"
        );
    }
}
