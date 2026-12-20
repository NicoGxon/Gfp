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

const SELECT_PRESUPUESTOS: &str = "
SELECT p.id, p.anio, p.mes, p.categoria_id, m.codigo, m.decimales, p.monto
FROM presupuestos p
INNER JOIN monedas m ON m.codigo = p.moneda_codigo
";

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

fn recolectar_presupuestos(
    filas: rusqlite::MappedRows<'_, fn(&rusqlite::Row<'_>) -> rusqlite::Result<FilaPresupuesto>>,
) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
    let mut resultado = Vec::new();
    for fila in filas {
        resultado.push(fila_a_presupuesto(fila.map_err(error_persistencia)?)?);
    }
    Ok(resultado)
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
        let sql = format!("{SELECT_PRESUPUESTOS} WHERE p.id = ?1");
        let fila = self
            .conn
            .borrow()
            .query_row(&sql, params![id.0], extraer_fila)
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
        let sql = format!(
            "{SELECT_PRESUPUESTOS} WHERE p.anio = ?1 AND p.mes = ?2 AND p.categoria_id = ?3 AND p.moneda_codigo = ?4"
        );
        let fila = self
            .conn
            .borrow()
            .query_row(
                &sql,
                params![periodo.anio(), periodo.mes(), categoria_id.0, codigo_moneda],
                extraer_fila,
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(fila_a_presupuesto).transpose()
    }

    fn listar(&self) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        let sql = format!("{SELECT_PRESUPUESTOS} ORDER BY p.anio, p.mes, p.id");
        let conn = self.conn.borrow();
        let mut stmt = conn.prepare(&sql).map_err(error_persistencia)?;
        let filas = stmt
            .query_map([], extraer_fila as fn(&rusqlite::Row<'_>) -> _)
            .map_err(error_persistencia)?;

        recolectar_presupuestos(filas)
    }

    fn listar_por_periodo(
        &self,
        periodo: PeriodoMensual,
    ) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        let sql = format!("{SELECT_PRESUPUESTOS} WHERE p.anio = ?1 AND p.mes = ?2 ORDER BY p.id");
        let conn = self.conn.borrow();
        let mut stmt = conn.prepare(&sql).map_err(error_persistencia)?;
        let filas = stmt
            .query_map(
                params![periodo.anio(), periodo.mes()],
                extraer_fila as fn(&rusqlite::Row<'_>) -> _,
            )
            .map_err(error_persistencia)?;

        recolectar_presupuestos(filas)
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
    fn crud_consultas_orden_y_errores_no_encontrado() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let (usd, cat_id) = preparar_moneda_y_categoria(&db);
        let mut repo = db.presupuestos();

        let dic = PeriodoMensual::nuevo(2026, 12).unwrap();
        let ene = PeriodoMensual::nuevo(2027, 1).unwrap();

        assert!(!repo.existe_con_categoria(cat_id).unwrap());
        assert!(!repo.existe_con_moneda("USD").unwrap());
        assert_eq!(repo.obtener_por_clave(dic, cat_id, "USD").unwrap(), None);

        // Guardar fuera de orden cronológico para verificar ORDER BY anio, mes, id
        let p_ene = repo
            .guardar(NuevoPresupuesto {
                periodo: ene,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 55_000,
                    moneda: usd.clone(),
                },
            })
            .unwrap();
        let p_dic = repo
            .guardar(NuevoPresupuesto {
                periodo: dic,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 50_000,
                    moneda: usd,
                },
            })
            .unwrap();

        assert_eq!(repo.obtener(p_dic.id).unwrap(), Some(p_dic.clone()));
        assert_eq!(repo.obtener(PresupuestoId(999)).unwrap(), None);
        assert_eq!(
            repo.obtener_por_clave(dic, cat_id, "USD").unwrap(),
            Some(p_dic.clone())
        );
        assert_eq!(repo.listar().unwrap(), vec![p_dic.clone(), p_ene.clone()]);
        assert_eq!(repo.listar_por_periodo(dic).unwrap(), vec![p_dic.clone()]);
        assert_eq!(repo.listar_por_periodo(ene).unwrap(), vec![p_ene.clone()]);
        assert!(repo.existe_con_categoria(cat_id).unwrap());
        assert!(repo.existe_con_moneda("USD").unwrap());
        assert!(!repo.existe_con_categoria(CategoriaId(999)).unwrap());
        assert!(!repo.existe_con_moneda("EUR").unwrap());

        let mut editado = p_dic.clone();
        editado.monto.monto = 62_000;
        assert_eq!(repo.actualizar(editado.clone()).unwrap(), editado);
        assert_eq!(repo.obtener(p_dic.id).unwrap(), Some(editado.clone()));

        let mut inexistente = editado;
        inexistente.id = PresupuestoId(999);
        assert_eq!(
            repo.actualizar(inexistente),
            Err(ErrorFinanzas::PresupuestoNoEncontrado(PresupuestoId(999)))
        );

        let eliminado = repo.eliminar(p_ene.id).unwrap();
        assert_eq!(eliminado.id, p_ene.id);
        assert_eq!(
            repo.eliminar(p_ene.id),
            Err(ErrorFinanzas::PresupuestoNoEncontrado(p_ene.id))
        );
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
        assert!(matches!(
            repo.guardar(NuevoPresupuesto {
                periodo: dic,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 50_000,
                    moneda: usd.clone(),
                },
            }),
            Err(ErrorFinanzas::Persistencia(_))
        ));

        // Monto <= 0 rechazado por CHECK
        let ene = PeriodoMensual::nuevo(2027, 1).unwrap();
        assert!(matches!(
            repo.guardar(NuevoPresupuesto {
                periodo: ene,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 0,
                    moneda: usd.clone(),
                },
            }),
            Err(ErrorFinanzas::Persistencia(_))
        ));

        // Mes fuera de 1..=12 rechazado por CHECK en SQLite
        let mes_invalido = repo.conn.borrow().execute(
            "INSERT INTO presupuestos (anio, mes, categoria_id, moneda_codigo, monto) VALUES (2027, 13, ?1, 'USD', 1000)",
            params![cat_id.0],
        );
        assert!(mes_invalido.is_err());

        // Categoría y moneda inexistentes rechazadas por FK
        assert!(matches!(
            repo.guardar(NuevoPresupuesto {
                periodo: ene,
                categoria_id: CategoriaId(999),
                monto: Dinero {
                    monto: 10_000,
                    moneda: usd,
                },
            }),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            repo.guardar(NuevoPresupuesto {
                periodo: ene,
                categoria_id: cat_id,
                monto: Dinero {
                    monto: 10_000,
                    moneda: Moneda {
                        codigo: "NOEXISTE".into(),
                        decimales: 2,
                    },
                },
            }),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }
}
