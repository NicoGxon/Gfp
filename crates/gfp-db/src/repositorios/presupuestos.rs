use std::cell::RefCell;
use std::rc::Rc;

use gfp_dominio::entidades::{
    CategoriaId, Dinero, Moneda, NuevoPresupuesto, PeriodoMensual, Presupuesto, PresupuestoId,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioPresupuestos;
use rusqlite::{Connection, OptionalExtension, params};

pub struct SqliteRepoPresupuestos {
    conn: Rc<RefCell<Connection>>,
}

impl SqliteRepoPresupuestos {
    pub(crate) fn nuevo(conn: Rc<RefCell<Connection>>) -> Self {
        Self { conn }
    }
}

fn error_persistencia(err: rusqlite::Error) -> ErrorFinanzas {
    ErrorFinanzas::Persistencia(err.to_string())
}

type FilaPresupuesto = (i64, i32, u8, i64, String, u8, i64);

fn extraer_fila(row: &rusqlite::Row<'_>) -> rusqlite::Result<FilaPresupuesto> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
    ))
}

fn fila_a_presupuesto(fila: FilaPresupuesto) -> Result<Presupuesto, ErrorFinanzas> {
    let (id, anio, mes, categoria_id, moneda_codigo, decimales, monto) = fila;
    Ok(Presupuesto {
        id: PresupuestoId(id),
        periodo: PeriodoMensual::nuevo(anio, mes)?,
        categoria_id: CategoriaId(categoria_id),
        monto: Dinero {
            monto,
            moneda: Moneda {
                codigo: moneda_codigo,
                decimales,
            },
        },
    })
}

impl RepositorioPresupuestos for SqliteRepoPresupuestos {
    fn guardar(&mut self, nuevo: NuevoPresupuesto) -> Result<Presupuesto, ErrorFinanzas> {
        let conn = self.conn.borrow();
        conn.execute(
            "INSERT INTO presupuestos (anio, mes, categoria_id, moneda_codigo, monto)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                nuevo.periodo.anio(),
                nuevo.periodo.mes(),
                nuevo.categoria_id.0,
                nuevo.monto.moneda.codigo,
                nuevo.monto.monto,
            ],
        )
        .map_err(error_persistencia)?;

        let id = PresupuestoId(conn.last_insert_rowid());
        Ok(Presupuesto {
            id,
            periodo: nuevo.periodo,
            categoria_id: nuevo.categoria_id,
            monto: nuevo.monto,
        })
    }

    fn obtener(&self, id: PresupuestoId) -> Result<Option<Presupuesto>, ErrorFinanzas> {
        let fila = self
            .conn
            .borrow()
            .query_row(
                "SELECT p.id, p.anio, p.mes, p.categoria_id, m.codigo, m.decimales, p.monto
                 FROM presupuestos p
                 INNER JOIN monedas m ON m.codigo = p.moneda_codigo
                 WHERE p.id = ?1",
                params![id.0],
                extraer_fila,
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(fila_a_presupuesto).transpose()
    }

    fn obtener_por_clave(
        &self,
        periodo: PeriodoMensual,
        categoria_id: CategoriaId,
        codigo_moneda: &str,
    ) -> Result<Option<Presupuesto>, ErrorFinanzas> {
        let fila = self
            .conn
            .borrow()
            .query_row(
                "SELECT p.id, p.anio, p.mes, p.categoria_id, m.codigo, m.decimales, p.monto
                 FROM presupuestos p
                 INNER JOIN monedas m ON m.codigo = p.moneda_codigo
                 WHERE p.anio = ?1 AND p.mes = ?2 AND p.categoria_id = ?3 AND p.moneda_codigo = ?4",
                params![periodo.anio(), periodo.mes(), categoria_id.0, codigo_moneda],
                extraer_fila,
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(fila_a_presupuesto).transpose()
    }

    fn listar(&self) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.anio, p.mes, p.categoria_id, m.codigo, m.decimales, p.monto
                 FROM presupuestos p
                 INNER JOIN monedas m ON m.codigo = p.moneda_codigo
                 ORDER BY p.anio, p.mes, p.id",
            )
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map([], extraer_fila)
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_presupuesto(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
    }

    fn listar_por_periodo(
        &self,
        periodo: PeriodoMensual,
    ) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.anio, p.mes, p.categoria_id, m.codigo, m.decimales, p.monto
                 FROM presupuestos p
                 INNER JOIN monedas m ON m.codigo = p.moneda_codigo
                 WHERE p.anio = ?1 AND p.mes = ?2
                 ORDER BY p.id",
            )
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map(params![periodo.anio(), periodo.mes()], extraer_fila)
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_presupuesto(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
    }

    fn actualizar(&mut self, presupuesto: Presupuesto) -> Result<Presupuesto, ErrorFinanzas> {
        let filas = self
            .conn
            .borrow()
            .execute(
                "UPDATE presupuestos
                 SET anio = ?2, mes = ?3, categoria_id = ?4, moneda_codigo = ?5, monto = ?6
                 WHERE id = ?1",
                params![
                    presupuesto.id.0,
                    presupuesto.periodo.anio(),
                    presupuesto.periodo.mes(),
                    presupuesto.categoria_id.0,
                    presupuesto.monto.moneda.codigo,
                    presupuesto.monto.monto,
                ],
            )
            .map_err(error_persistencia)?;

        if filas == 0 {
            return Err(ErrorFinanzas::PresupuestoNoEncontrado(presupuesto.id));
        }

        Ok(presupuesto)
    }

    fn eliminar(&mut self, id: PresupuestoId) -> Result<Presupuesto, ErrorFinanzas> {
        let existente = self
            .obtener(id)?
            .ok_or(ErrorFinanzas::PresupuestoNoEncontrado(id))?;

        self.conn
            .borrow()
            .execute("DELETE FROM presupuestos WHERE id = ?1", params![id.0])
            .map_err(error_persistencia)?;

        Ok(existente)
    }

    fn existe_con_categoria(&self, categoria_id: CategoriaId) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM presupuestos WHERE categoria_id = ?1)",
                params![categoria_id.0],
                |row| row.get(0),
            )
            .map_err(error_persistencia)
    }

    fn existe_con_moneda(&self, codigo_moneda: &str) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM presupuestos WHERE moneda_codigo = ?1)",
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
    use gfp_dominio::entidades::{DireccionFlujo, NuevaCategoria};
    use gfp_dominio::repositorios::{RepositorioCategorias, RepositorioMonedas};

    fn preparar_moneda_y_categoria(db: &BaseDatosSqlite) -> (Moneda, CategoriaId) {
        let usd = Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        };
        db.monedas().guardar(usd.clone()).unwrap();
        let cat = db
            .categorias()
            .guardar(NuevaCategoria {
                nombre: "Alimentación".to_string(),
                tipo: DireccionFlujo::Salida,
            })
            .unwrap();
        (usd, cat.id)
    }

    #[test]
    fn guardar_obtener_clave_listar_actualizar_y_eliminar() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let (usd, cat_id) = preparar_moneda_y_categoria(&db);
        let mut repo = db.presupuestos();

        let dic = PeriodoMensual::nuevo(2026, 12).unwrap();
        let ene = PeriodoMensual::nuevo(2027, 1).unwrap();

        let p1 = repo
            .guardar(NuevoPresupuesto {
                periodo: dic,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 50_000,
                    moneda: usd.clone(),
                },
            })
            .unwrap();
        let p2 = repo
            .guardar(NuevoPresupuesto {
                periodo: ene,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 55_000,
                    moneda: usd.clone(),
                },
            })
            .unwrap();

        assert_eq!(repo.obtener(p1.id).unwrap(), Some(p1.clone()));
        assert_eq!(
            repo.obtener_por_clave(dic, cat_id, "USD").unwrap(),
            Some(p1.clone())
        );
        assert_eq!(repo.listar().unwrap().len(), 2);
        assert_eq!(repo.listar_por_periodo(dic).unwrap(), vec![p1.clone()]);
        assert_eq!(repo.listar_por_periodo(ene).unwrap(), vec![p2.clone()]);
        assert!(repo.existe_con_categoria(cat_id).unwrap());
        assert!(repo.existe_con_moneda("USD").unwrap());

        let mut editado = p1.clone();
        editado.monto.monto = 62_000;
        let actualizado = repo.actualizar(editado.clone()).unwrap();
        assert_eq!(actualizado, editado);
        assert_eq!(repo.obtener(p1.id).unwrap(), Some(editado));

        let eliminado = repo.eliminar(p2.id).unwrap();
        assert_eq!(eliminado.id, p2.id);
        assert_eq!(repo.listar().unwrap().len(), 1);
    }

    #[test]
    fn restricciones_unique_fk_y_check_en_sqlite() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let (usd, cat_id) = preparar_moneda_y_categoria(&db);
        let mut repo = db.presupuestos();
        let dic = PeriodoMensual::nuevo(2026, 12).unwrap();

        repo.guardar(NuevoPresupuesto {
            periodo: dic,
            categoria_id: cat_id,
            monto: Dinero {
                monto: 40_000,
                moneda: usd.clone(),
            },
        })
        .unwrap();

        // Duplicado por UNIQUE(anio, mes, categoria_id, moneda_codigo)
        let dup = repo.guardar(NuevoPresupuesto {
            periodo: dic,
            categoria_id: cat_id,
            monto: Dinero {
                monto: 50_000,
                moneda: usd.clone(),
            },
        });
        assert!(matches!(dup, Err(ErrorFinanzas::Persistencia(_))));

        // Monto <= 0 rechazado por CHECK
        let ene = PeriodoMensual::nuevo(2027, 1).unwrap();
        let monto_cero = repo.guardar(NuevoPresupuesto {
            periodo: ene,
            categoria_id: cat_id,
            monto: Dinero {
                monto: 0,
                moneda: usd.clone(),
            },
        });
        assert!(matches!(monto_cero, Err(ErrorFinanzas::Persistencia(_))));

        // Categoría inexistente rechazada por FK
        let fk_cat = repo.guardar(NuevoPresupuesto {
            periodo: ene,
            categoria_id: CategoriaId(999),
            monto: Dinero {
                monto: 10_000,
                moneda: usd,
            },
        });
        assert!(matches!(fk_cat, Err(ErrorFinanzas::Persistencia(_))));

        // Moneda inexistente rechazada por FK
        let fk_mon = repo.guardar(NuevoPresupuesto {
            periodo: ene,
            categoria_id: cat_id,
            monto: Dinero {
                monto: 10_000,
                moneda: Moneda {
                    codigo: "NOEXISTE".to_string(),
                    decimales: 2,
                },
            },
        });
        assert!(matches!(fk_mon, Err(ErrorFinanzas::Persistencia(_))));
    }
}
