use std::cell::RefCell;
use std::rc::Rc;

use gfp_dominio::entidades::{Categoria, CategoriaId, NuevaCategoria};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioCategorias;
use rusqlite::{Connection, OptionalExtension, params};

use crate::mapeo::{direccion_a_str, str_a_direccion};

pub struct SqliteRepoCategorias {
    conn: Rc<RefCell<Connection>>,
}

impl SqliteRepoCategorias {
    pub(crate) fn nuevo(conn: Rc<RefCell<Connection>>) -> Self {
        Self { conn }
    }
}

fn error_persistencia(err: rusqlite::Error) -> ErrorFinanzas {
    ErrorFinanzas::Persistencia(err.to_string())
}

fn fila_a_categoria(id: i64, nombre: String, tipo_txt: String) -> Result<Categoria, ErrorFinanzas> {
    Ok(Categoria {
        id: CategoriaId(id),
        nombre,
        tipo: str_a_direccion(&tipo_txt)?,
    })
}

impl RepositorioCategorias for SqliteRepoCategorias {
    fn guardar(&mut self, nueva: NuevaCategoria) -> Result<Categoria, ErrorFinanzas> {
        let tipo_txt = direccion_a_str(&nueva.tipo);
        let conn = self.conn.borrow();
        conn.execute(
            "INSERT INTO categorias (nombre, tipo) VALUES (?1, ?2)",
            params![nueva.nombre, tipo_txt],
        )
        .map_err(error_persistencia)?;

        let id = CategoriaId(conn.last_insert_rowid());
        Ok(Categoria {
            id,
            nombre: nueva.nombre,
            tipo: nueva.tipo,
        })
    }

    fn obtener(&self, id: CategoriaId) -> Result<Option<Categoria>, ErrorFinanzas> {
        let fila: Option<(i64, String, String)> = self
            .conn
            .borrow()
            .query_row(
                "SELECT id, nombre, tipo FROM categorias WHERE id = ?1",
                params![id.0],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(|(id_val, nombre, tipo)| fila_a_categoria(id_val, nombre, tipo))
            .transpose()
    }

    fn listar(&self) -> Result<Vec<Categoria>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare("SELECT id, nombre, tipo FROM categorias ORDER BY id")
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            let (id_val, nombre, tipo) = fila.map_err(error_persistencia)?;
            resultado.push(fila_a_categoria(id_val, nombre, tipo)?);
        }
        Ok(resultado)
    }

    fn actualizar(&mut self, categoria: Categoria) -> Result<Categoria, ErrorFinanzas> {
        let tipo_txt = direccion_a_str(&categoria.tipo);
        let filas = self
            .conn
            .borrow()
            .execute(
                "UPDATE categorias SET nombre = ?2, tipo = ?3 WHERE id = ?1",
                params![categoria.id.0, categoria.nombre, tipo_txt],
            )
            .map_err(error_persistencia)?;

        if filas == 0 {
            return Err(ErrorFinanzas::CategoriaNoEncontrada(categoria.id));
        }

        Ok(categoria)
    }

    fn eliminar(&mut self, id: CategoriaId) -> Result<Categoria, ErrorFinanzas> {
        let categoria = self
            .obtener(id)?
            .ok_or(ErrorFinanzas::CategoriaNoEncontrada(id))?;

        self.conn
            .borrow()
            .execute("DELETE FROM categorias WHERE id = ?1", params![id.0])
            .map_err(error_persistencia)?;

        Ok(categoria)
    }

    fn existe(&self, id: CategoriaId) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM categorias WHERE id = ?1)",
                params![id.0],
                |row| row.get(0),
            )
            .map_err(error_persistencia)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseDatosSqlite;
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, Moneda, NaiveDate,
        NuevaCuenta, NuevoMovimiento, TipoCuenta,
    };
    use gfp_dominio::repositorios::{RepositorioCuentas, RepositorioMonedas, RepositorioMovimientos};

    #[test]
    fn guardar_obtener_y_existe_categoria() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let mut repo = db.categorias();

        let guardada = repo
            .guardar(NuevaCategoria {
                nombre: "Salario".to_string(),
                tipo: DireccionFlujo::Entrada,
            })
            .expect("Debe guardar categoría");
        assert!(guardada.id.0 > 0);
        assert!(repo.existe(guardada.id).unwrap());
        assert!(!repo.existe(CategoriaId(999)).unwrap());
        assert_eq!(repo.obtener(guardada.id).unwrap(), Some(guardada));
        assert_eq!(repo.obtener(CategoriaId(999)).unwrap(), None);
    }

    #[test]
    fn listar_actualizar_y_eliminar_categoria() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let mut repo = db.categorias();

        let renta = repo
            .guardar(NuevaCategoria {
                nombre: "Renta".to_string(),
                tipo: DireccionFlujo::Salida,
            })
            .unwrap();
        let servicios = repo
            .guardar(NuevaCategoria {
                nombre: "Servicios".to_string(),
                tipo: DireccionFlujo::Salida,
            })
            .unwrap();

        assert_eq!(repo.listar().unwrap().len(), 2);

        let actualizada = repo
            .actualizar(Categoria {
                id: renta.id,
                nombre: "Alquiler".to_string(),
                tipo: DireccionFlujo::Salida,
            })
            .expect("Debe actualizar categoría");
        assert_eq!(actualizada.nombre, "Alquiler");

        let eliminada = repo
            .eliminar(servicios.id)
            .expect("Debe eliminar categoría");
        assert_eq!(eliminada.id, servicios.id);
        assert_eq!(repo.listar().unwrap().len(), 1);
    }

    #[test]
    fn restriccion_fk_impide_eliminar_categoria_referenciada_por_movimiento() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let usd = Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        };
        db.monedas().guardar(usd.clone()).unwrap();
        let cuenta = db
            .cuentas()
            .guardar(NuevaCuenta {
                nombre: "Banco".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 10_000,
            })
            .unwrap();
        let renta = db
            .categorias()
            .guardar(NuevaCategoria {
                nombre: "Renta".to_string(),
                tipo: DireccionFlujo::Salida,
            })
            .unwrap();
        db.movimientos()
            .guardar(NuevoMovimiento {
                fecha: NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
                monto: Dinero {
                    monto: 5_000,
                    moneda: usd,
                },
                cuenta_id: cuenta.id,
                categoria_id: Some(renta.id),
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Renta marzo".to_string(),
                estado: EstadoTransaccion::Completado,
                movimiento_asociado_id: None,
                deuda_id: None,
                cuotas_totales: None,
            })
            .unwrap();

        let resultado = db.categorias().eliminar(renta.id);
        assert!(
            matches!(resultado, Err(ErrorFinanzas::Persistencia(_))),
            "La restricción FOREIGN KEY debe impedir eliminar una categoría usada en movimientos"
        );
    }
}
