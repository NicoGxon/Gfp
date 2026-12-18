use std::cell::RefCell;
use std::rc::Rc;

use gfp_dominio::entidades::{
    CategoriaId, CuentaId, Dinero, Moneda, Movimiento, MovimientoId, NuevoMovimiento,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioMovimientos;
use rusqlite::{params, Connection, OptionalExtension};

use crate::mapeo::{
    clasificacion_a_str, direccion_a_str, estado_a_str, fecha_a_str, str_a_clasificacion,
    str_a_direccion, str_a_estado, str_a_fecha,
};

pub struct SqliteRepoMovimientos {
    conn: Rc<RefCell<Connection>>,
}

impl SqliteRepoMovimientos {
    pub(crate) fn nuevo(conn: Rc<RefCell<Connection>>) -> Self {
        Self { conn }
    }
}

fn error_persistencia(err: rusqlite::Error) -> ErrorFinanzas {
    ErrorFinanzas::Persistencia(err.to_string())
}

type FilaMovimiento = (
    i64,
    String,
    i64,
    String,
    u8,
    i64,
    Option<i64>,
    String,
    String,
    String,
    String,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);

fn fila_a_movimiento(fila: FilaMovimiento) -> Result<Movimiento, ErrorFinanzas> {
    let (
        id,
        fecha_txt,
        monto,
        moneda_codigo,
        decimales,
        cuenta_id,
        categoria_id,
        transaccion_txt,
        tipo_txt,
        descripcion,
        estado_txt,
        movimiento_asociado_id,
        deuda_id,
        cuotas_totales,
    ) = fila;

    let cuotas_totales = cuotas_totales
        .map(|v| {
            u16::try_from(v).map_err(|_| {
                ErrorFinanzas::Persistencia(format!("Número de cuotas inválido en BD: {v}"))
            })
        })
        .transpose()?;

    Ok(Movimiento {
        id: MovimientoId(id),
        fecha: str_a_fecha(&fecha_txt)?,
        monto: Dinero {
            monto,
            moneda: Moneda {
                codigo: moneda_codigo,
                decimales,
            },
        },
        cuenta_id: CuentaId(cuenta_id),
        categoria_id: categoria_id.map(CategoriaId),
        transaccion: str_a_clasificacion(&transaccion_txt)?,
        tipo: str_a_direccion(&tipo_txt)?,
        descripcion,
        estado: str_a_estado(&estado_txt)?,
        movimiento_asociado_id: movimiento_asociado_id.map(MovimientoId),
        deuda_id: deuda_id.map(MovimientoId),
        cuotas_totales,
    })
}

fn extraer_fila(row: &rusqlite::Row<'_>) -> rusqlite::Result<FilaMovimiento> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
    ))
}

impl RepositorioMovimientos for SqliteRepoMovimientos {
    fn guardar(&mut self, nuevo: NuevoMovimiento) -> Result<Movimiento, ErrorFinanzas> {
        let fecha_txt = fecha_a_str(&nuevo.fecha);
        let transaccion_txt = clasificacion_a_str(&nuevo.transaccion);
        let tipo_txt = direccion_a_str(&nuevo.tipo);
        let estado_txt = estado_a_str(&nuevo.estado);
        let cat_id_raw = nuevo.categoria_id.map(|c| c.0);
        let asociado_id_raw = nuevo.movimiento_asociado_id.map(|m| m.0);
        let deuda_id_raw = nuevo.deuda_id.map(|m| m.0);
        let cuotas_raw = nuevo.cuotas_totales.map(i64::from);

        let conn = self.conn.borrow();
        conn.execute(
            "INSERT INTO movimientos (
                fecha, monto, moneda_codigo, cuenta_id, categoria_id,
                transaccion, tipo, descripcion, estado, movimiento_asociado_id,
                deuda_id, cuotas_totales
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                fecha_txt,
                nuevo.monto.monto,
                nuevo.monto.moneda.codigo,
                nuevo.cuenta_id.0,
                cat_id_raw,
                transaccion_txt,
                tipo_txt,
                nuevo.descripcion,
                estado_txt,
                asociado_id_raw,
                deuda_id_raw,
                cuotas_raw,
            ],
        )
        .map_err(error_persistencia)?;

        let id = MovimientoId(conn.last_insert_rowid());
        Ok(Movimiento {
            id,
            fecha: nuevo.fecha,
            monto: nuevo.monto,
            cuenta_id: nuevo.cuenta_id,
            categoria_id: nuevo.categoria_id,
            transaccion: nuevo.transaccion,
            tipo: nuevo.tipo,
            descripcion: nuevo.descripcion,
            estado: nuevo.estado,
            movimiento_asociado_id: nuevo.movimiento_asociado_id,
            deuda_id: nuevo.deuda_id,
            cuotas_totales: nuevo.cuotas_totales,
        })
    }

    fn obtener(&self, id: MovimientoId) -> Result<Option<Movimiento>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let fila = conn
            .query_row(
                "SELECT mv.id, mv.fecha, mv.monto, mo.codigo, mo.decimales,
                        mv.cuenta_id, mv.categoria_id, mv.transaccion, mv.tipo,
                        mv.descripcion, mv.estado, mv.movimiento_asociado_id,
                        mv.deuda_id, mv.cuotas_totales
                 FROM movimientos mv
                 INNER JOIN monedas mo ON mo.codigo = mv.moneda_codigo
                 WHERE mv.id = ?1",
                params![id.0],
                extraer_fila,
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(fila_a_movimiento).transpose()
    }

    fn listar(&self) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare(
                "SELECT mv.id, mv.fecha, mv.monto, mo.codigo, mo.decimales,
                        mv.cuenta_id, mv.categoria_id, mv.transaccion, mv.tipo,
                        mv.descripcion, mv.estado, mv.movimiento_asociado_id,
                        mv.deuda_id, mv.cuotas_totales
                 FROM movimientos mv
                 INNER JOIN monedas mo ON mo.codigo = mv.moneda_codigo
                 ORDER BY mv.id",
            )
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map([], extraer_fila)
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_movimiento(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
    }

    fn listar_por_cuenta(&self, cuenta_id: CuentaId) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare(
                "SELECT mv.id, mv.fecha, mv.monto, mo.codigo, mo.decimales,
                        mv.cuenta_id, mv.categoria_id, mv.transaccion, mv.tipo,
                        mv.descripcion, mv.estado, mv.movimiento_asociado_id,
                        mv.deuda_id, mv.cuotas_totales
                 FROM movimientos mv
                 INNER JOIN monedas mo ON mo.codigo = mv.moneda_codigo
                 WHERE mv.cuenta_id = ?1
                 ORDER BY mv.id",
            )
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map(params![cuenta_id.0], extraer_fila)
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_movimiento(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
    }

    fn listar_por_deuda(&self, deuda_id: MovimientoId) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn
            .prepare(
                "SELECT mv.id, mv.fecha, mv.monto, mo.codigo, mo.decimales,
                        mv.cuenta_id, mv.categoria_id, mv.transaccion, mv.tipo,
                        mv.descripcion, mv.estado, mv.movimiento_asociado_id,
                        mv.deuda_id, mv.cuotas_totales
                 FROM movimientos mv
                 INNER JOIN monedas mo ON mo.codigo = mv.moneda_codigo
                 WHERE mv.deuda_id = ?1
                 ORDER BY mv.fecha, mv.id",
            )
            .map_err(error_persistencia)?;
        let filas = stmt
            .query_map(params![deuda_id.0], extraer_fila)
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_movimiento(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
    }

    fn actualizar(&mut self, movimiento: Movimiento) -> Result<Movimiento, ErrorFinanzas> {
        let fecha_txt = fecha_a_str(&movimiento.fecha);
        let transaccion_txt = clasificacion_a_str(&movimiento.transaccion);
        let tipo_txt = direccion_a_str(&movimiento.tipo);
        let estado_txt = estado_a_str(&movimiento.estado);
        let cat_id_raw = movimiento.categoria_id.map(|c| c.0);
        let asociado_id_raw = movimiento.movimiento_asociado_id.map(|m| m.0);
        let deuda_id_raw = movimiento.deuda_id.map(|m| m.0);
        let cuotas_raw = movimiento.cuotas_totales.map(i64::from);

        let filas = self
            .conn
            .borrow()
            .execute(
                "UPDATE movimientos
                 SET fecha = ?1, monto = ?2, moneda_codigo = ?3, cuenta_id = ?4,
                     categoria_id = ?5, transaccion = ?6, tipo = ?7,
                     descripcion = ?8, estado = ?9, movimiento_asociado_id = ?10,
                     deuda_id = ?11, cuotas_totales = ?12
                 WHERE id = ?13",
                params![
                    fecha_txt,
                    movimiento.monto.monto,
                    movimiento.monto.moneda.codigo,
                    movimiento.cuenta_id.0,
                    cat_id_raw,
                    transaccion_txt,
                    tipo_txt,
                    movimiento.descripcion,
                    estado_txt,
                    asociado_id_raw,
                    deuda_id_raw,
                    cuotas_raw,
                    movimiento.id.0,
                ],
            )
            .map_err(error_persistencia)?;

        if filas == 0 {
            return Err(ErrorFinanzas::MovimientoNoEncontrado(movimiento.id));
        }

        Ok(movimiento)
    }

    fn eliminar(&mut self, id: MovimientoId) -> Result<Movimiento, ErrorFinanzas> {
        let existente = self
            .obtener(id)?
            .ok_or(ErrorFinanzas::MovimientoNoEncontrado(id))?;

        self.conn
            .borrow()
            .execute("DELETE FROM movimientos WHERE id = ?1", params![id.0])
            .map_err(error_persistencia)?;

        Ok(existente)
    }

    fn existe_con_categoria(&self, categoria_id: CategoriaId) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM movimientos WHERE categoria_id = ?1)",
                params![categoria_id.0],
                |row| row.get(0),
            )
            .map_err(error_persistencia)
    }

    fn tiene_pagos_vinculados(&self, deuda_id: MovimientoId) -> Result<bool, ErrorFinanzas> {
        self.conn
            .borrow()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM movimientos WHERE deuda_id = ?1)",
                params![deuda_id.0],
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
        ClasificacionTransaccion, DireccionFlujo, EstadoTransaccion, NaiveDate, NuevaCuenta,
        TipoCuenta,
    };
    use gfp_dominio::repositorios::{RepositorioCuentas, RepositorioMonedas};

    fn preparar_moneda_y_cuentas(db: &BaseDatosSqlite) -> (Moneda, CuentaId, CuentaId) {
        let usd = Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        };
        db.monedas().guardar(usd.clone()).unwrap();
        let cta1 = db
            .cuentas()
            .guardar(NuevaCuenta {
                nombre: "Banco".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 100_000,
            })
            .unwrap();
        let cta2 = db
            .cuentas()
            .guardar(NuevaCuenta {
                nombre: "Efectivo".to_string(),
                tipo: TipoCuenta::Efectivo,
                moneda: usd.clone(),
                saldo: 20_000,
            })
            .unwrap();
        (usd, cta1.id, cta2.id)
    }

    #[test]
    fn ids_autoincrementales_son_unicos() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let (usd, cta1, _) = preparar_moneda_y_cuentas(&db);
        let mut repo = db.movimientos();

        let m1 = repo
            .guardar(NuevoMovimiento {
                fecha: NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
                monto: Dinero {
                    monto: 1_000,
                    moneda: usd.clone(),
                },
                cuenta_id: cta1,
                categoria_id: None,
                transaccion: ClasificacionTransaccion::Ingreso,
                tipo: DireccionFlujo::Entrada,
                descripcion: "Primero".to_string(),
                estado: EstadoTransaccion::Completado,
                movimiento_asociado_id: None,
                deuda_id: None,
                cuotas_totales: None,
            })
            .unwrap();

        let m2 = repo
            .guardar(NuevoMovimiento {
                fecha: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
                monto: Dinero {
                    monto: 2_000,
                    moneda: usd,
                },
                cuenta_id: cta1,
                categoria_id: None,
                transaccion: ClasificacionTransaccion::Ingreso,
                tipo: DireccionFlujo::Entrada,
                descripcion: "Segundo".to_string(),
                estado: EstadoTransaccion::Completado,
                movimiento_asociado_id: None,
                deuda_id: None,
                cuotas_totales: None,
            })
            .unwrap();

        assert!(m1.id.0 > 0);
        assert!(m2.id.0 > m1.id.0);
    }

    #[test]
    fn guardar_listar_y_listar_por_cuenta() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let (usd, cta1, cta2) = preparar_moneda_y_cuentas(&db);
        let mut repo = db.movimientos();

        let mov1 = repo
            .guardar(NuevoMovimiento {
                fecha: NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
                monto: Dinero {
                    monto: 5_000,
                    moneda: usd.clone(),
                },
                cuenta_id: cta1,
                categoria_id: None,
                transaccion: ClasificacionTransaccion::Ingreso,
                tipo: DireccionFlujo::Entrada,
                descripcion: "Depósito".to_string(),
                estado: EstadoTransaccion::Completado,
                movimiento_asociado_id: None,
                deuda_id: None,
                cuotas_totales: None,
            })
            .expect("Debe guardar mov1");

        let mov2 = repo
            .guardar(NuevoMovimiento {
                fecha: NaiveDate::from_ymd_opt(2026, 3, 11).unwrap(),
                monto: Dinero {
                    monto: 1_500,
                    moneda: usd,
                },
                cuenta_id: cta2,
                categoria_id: None,
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Café".to_string(),
                estado: EstadoTransaccion::Pendiente,
                movimiento_asociado_id: None,
                deuda_id: None,
                cuotas_totales: None,
            })
            .expect("Debe guardar mov2");

        let todos = repo.listar().unwrap();
        assert_eq!(todos.len(), 2);

        let de_cta1 = repo.listar_por_cuenta(cta1).unwrap();
        assert_eq!(de_cta1, vec![mov1]);

        let de_cta2 = repo.listar_por_cuenta(cta2).unwrap();
        assert_eq!(de_cta2, vec![mov2]);
    }

    #[test]
    fn restriccion_fk_impide_guardar_movimiento_con_cuenta_inexistente() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let usd = Moneda {
            codigo: "USD".to_string(),
            decimales: 2,
        };
        db.monedas().guardar(usd.clone()).unwrap();

        let mut repo = db.movimientos();
        let resultado = repo.guardar(NuevoMovimiento {
            fecha: NaiveDate::from_ymd_opt(2026, 3, 12).unwrap(),
            monto: Dinero {
                monto: 500,
                moneda: usd,
            },
            cuenta_id: CuentaId(999),
            categoria_id: None,
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Huérfano".to_string(),
            estado: EstadoTransaccion::Completado,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales: None,
        });

        assert!(
            matches!(resultado, Err(ErrorFinanzas::Persistencia(_))),
            "La restricción FOREIGN KEY de SQLite debe rechazar un movimiento con cuenta_id inexistente"
        );
    }

    #[test]
    fn obtener_actualizar_y_eliminar_movimiento() {
        let db = BaseDatosSqlite::en_memoria().expect("Error al abrir BD en memoria");
        let (usd, cta1, cta2) = preparar_moneda_y_cuentas(&db);
        let mut repo = db.movimientos();

        let creado = repo
            .guardar(NuevoMovimiento {
                fecha: NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
                monto: Dinero {
                    monto: 4_000,
                    moneda: usd.clone(),
                },
                cuenta_id: cta1,
                categoria_id: None,
                transaccion: ClasificacionTransaccion::Gasto,
                tipo: DireccionFlujo::Salida,
                descripcion: "Almuerzo".to_string(),
                estado: EstadoTransaccion::Completado,
                movimiento_asociado_id: None,
                deuda_id: None,
                cuotas_totales: None,
            })
            .unwrap();

        assert_eq!(repo.obtener(creado.id).unwrap(), Some(creado.clone()));

        let mut editado = creado.clone();
        editado.cuenta_id = cta2;
        editado.monto.monto = 6_500;
        editado.descripcion = "Almuerzo ejecutivo".to_string();
        editado.estado = EstadoTransaccion::Pendiente;

        let actualizado = repo.actualizar(editado.clone()).unwrap();
        assert_eq!(actualizado, editado);
        assert_eq!(repo.obtener(creado.id).unwrap(), Some(editado));

        let eliminado = repo.eliminar(creado.id).unwrap();
        assert_eq!(eliminado.id, creado.id);
        assert_eq!(repo.obtener(creado.id).unwrap(), None);
    }
}
