use std::cell::RefCell;
use std::rc::Rc;

use gfp_dominio::entidades::{
    CategoriaId, CuentaId, Dinero, Moneda, Movimiento, MovimientoId, NuevoMovimiento,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::repositorios::RepositorioMovimientos;
use rusqlite::{Connection, OptionalExtension, params};

use crate::mapeo::{
    clasificacion_a_str, direccion_a_str, estado_a_str, fecha_a_str, str_a_clasificacion,
    str_a_direccion, str_a_estado, str_a_fecha,
};

macro_rules! select_movimientos {
    ($sufijo:expr) => {
        concat!(
            "SELECT mv.id, mv.fecha, mv.monto, mo.codigo, mo.decimales,
                    mv.cuenta_id, mv.categoria_id, mv.transaccion, mv.tipo,
                    mv.descripcion, mv.estado, mv.movimiento_asociado_id,
                    mv.deuda_id, mv.cuotas_totales
             FROM movimientos mv
             INNER JOIN monedas mo ON mo.codigo = mv.moneda_codigo
             ",
            $sufijo
        )
    };
}

pub struct SqliteRepoMovimientos {
    conn: Rc<RefCell<Connection>>,
}

impl SqliteRepoMovimientos {
    pub(crate) fn nuevo(conn: Rc<RefCell<Connection>>) -> Self {
        Self { conn }
    }

    fn listar_con_consulta(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        let conn = self.conn.borrow();
        let mut stmt = conn.prepare(sql).map_err(error_persistencia)?;
        let filas = stmt
            .query_map(params, extraer_fila)
            .map_err(error_persistencia)?;

        let mut resultado = Vec::new();
        for fila in filas {
            resultado.push(fila_a_movimiento(fila.map_err(error_persistencia)?)?);
        }
        Ok(resultado)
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
            u16::try_from(v).ok().filter(|&n| n > 0).ok_or_else(|| {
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
                select_movimientos!("WHERE mv.id = ?1"),
                params![id.0],
                extraer_fila,
            )
            .optional()
            .map_err(error_persistencia)?;

        fila.map(fila_a_movimiento).transpose()
    }

    fn listar(&self) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        self.listar_con_consulta(select_movimientos!("ORDER BY mv.id"), [])
    }

    fn listar_por_cuenta(&self, cuenta_id: CuentaId) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        self.listar_con_consulta(
            select_movimientos!("WHERE mv.cuenta_id = ?1 ORDER BY mv.id"),
            params![cuenta_id.0],
        )
    }

    fn listar_por_deuda(&self, deuda_id: MovimientoId) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        self.listar_con_consulta(
            select_movimientos!("WHERE mv.deuda_id = ?1 ORDER BY mv.fecha, mv.id"),
            params![deuda_id.0],
        )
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
        ClasificacionTransaccion, DireccionFlujo, EstadoTransaccion, NaiveDate, NuevaCategoria,
        NuevaCuenta, TipoCuenta,
    };
    use gfp_dominio::repositorios::{RepositorioCategorias, RepositorioCuentas, RepositorioMonedas};

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn preparar_moneda_y_cuentas(db: &BaseDatosSqlite) -> (Moneda, CuentaId, CuentaId) {
        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        db.monedas().guardar(usd.clone()).unwrap();
        let cta1 = db
            .cuentas()
            .guardar(NuevaCuenta {
                nombre: "Banco".into(),
                tipo: TipoCuenta::Banco,
                moneda: usd.clone(),
                saldo: 100_000,
            })
            .unwrap();
        let cta2 = db
            .cuentas()
            .guardar(NuevaCuenta {
                nombre: "Efectivo".into(),
                tipo: TipoCuenta::Efectivo,
                moneda: usd.clone(),
                saldo: 20_000,
            })
            .unwrap();
        (usd, cta1.id, cta2.id)
    }

    fn nuevo_gasto(cuenta_id: CuentaId, moneda: Moneda, fecha: NaiveDate, monto: i64) -> NuevoMovimiento {
        NuevoMovimiento {
            fecha,
            monto: Dinero { monto, moneda },
            cuenta_id,
            categoria_id: None,
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: "Gasto".into(),
            estado: EstadoTransaccion::Completado,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales: None,
        }
    }

    #[test]
    fn crud_consultas_y_errores_no_encontrado() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let (usd, cta1, cta2) = preparar_moneda_y_cuentas(&db);
        let cat = db
            .categorias()
            .guardar(NuevaCategoria {
                nombre: "Comida".into(),
                tipo: DireccionFlujo::Salida,
            })
            .unwrap();
        let mut repo = db.movimientos();

        assert!(!repo.existe_con_categoria(cat.id).unwrap());

        let mut m1_nuevo = nuevo_gasto(cta1, usd.clone(), fecha(2026, 3, 10), 5_000);
        m1_nuevo.categoria_id = Some(cat.id);
        let mov1 = repo.guardar(m1_nuevo).unwrap();
        let mov2 = repo
            .guardar(nuevo_gasto(cta2, usd.clone(), fecha(2026, 3, 11), 1_500))
            .unwrap();

        assert!(mov1.id.0 > 0 && mov2.id > mov1.id);
        assert_eq!(repo.obtener(mov1.id).unwrap(), Some(mov1.clone()));
        assert_eq!(repo.obtener(MovimientoId(999)).unwrap(), None);
        assert_eq!(repo.listar().unwrap(), vec![mov1.clone(), mov2.clone()]);
        assert_eq!(repo.listar_por_cuenta(cta1).unwrap(), vec![mov1.clone()]);
        assert_eq!(repo.listar_por_cuenta(cta2).unwrap(), vec![mov2.clone()]);
        assert!(repo.existe_con_categoria(cat.id).unwrap());
        assert!(!repo.existe_con_categoria(CategoriaId(999)).unwrap());

        let mut editado = mov1.clone();
        editado.cuenta_id = cta2;
        editado.monto.monto = 6_500;
        editado.descripcion = "Almuerzo ejecutivo".into();
        editado.estado = EstadoTransaccion::Pendiente;
        assert_eq!(repo.actualizar(editado.clone()).unwrap(), editado);
        assert_eq!(repo.obtener(mov1.id).unwrap(), Some(editado.clone()));

        let mut inexistente = editado;
        inexistente.id = MovimientoId(999);
        assert_eq!(
            repo.actualizar(inexistente),
            Err(ErrorFinanzas::MovimientoNoEncontrado(MovimientoId(999)))
        );

        let eliminado = repo.eliminar(mov2.id).unwrap();
        assert_eq!(eliminado.id, mov2.id);
        assert_eq!(repo.obtener(mov2.id).unwrap(), None);
        assert_eq!(
            repo.eliminar(mov2.id),
            Err(ErrorFinanzas::MovimientoNoEncontrado(mov2.id))
        );
    }

    #[test]
    fn listar_por_deuda_ordena_por_fecha_y_detecta_pagos_vinculados() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let (usd, cta1, _) = preparar_moneda_y_cuentas(&db);
        let mut repo = db.movimientos();

        let mut sol_deuda = nuevo_gasto(cta1, usd.clone(), fecha(2026, 1, 10), 60_000);
        sol_deuda.estado = EstadoTransaccion::Pendiente;
        sol_deuda.cuotas_totales = Some(3);
        let deuda = repo.guardar(sol_deuda).unwrap();

        assert!(!repo.tiene_pagos_vinculados(deuda.id).unwrap());
        assert!(repo.listar_por_deuda(deuda.id).unwrap().is_empty());

        let mut pago = |f: NaiveDate, monto: i64| {
            let mut p = nuevo_gasto(cta1, usd.clone(), f, monto);
            p.transaccion = ClasificacionTransaccion::Transferencia;
            p.tipo = DireccionFlujo::Entrada;
            p.deuda_id = Some(deuda.id);
            repo.guardar(p).unwrap()
        };

        // Insertados fuera de orden cronológico para comprobar ORDER BY fecha, id
        let p_mar = pago(fecha(2026, 3, 15), 20_000);
        let p_feb_1 = pago(fecha(2026, 2, 10), 10_000);
        let p_feb_2 = pago(fecha(2026, 2, 10), 10_000);

        assert!(repo.tiene_pagos_vinculados(deuda.id).unwrap());
        let ids: Vec<_> = repo
            .listar_por_deuda(deuda.id)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, [p_feb_1.id, p_feb_2.id, p_mar.id]);
    }

    #[test]
    fn restricciones_sqlite_fk_check_y_politicas_on_delete() {
        let db = BaseDatosSqlite::en_memoria().unwrap();
        let (usd, cta1, _) = preparar_moneda_y_cuentas(&db);
        let mut repo = db.movimientos();

        // FK cuenta inexistente
        assert!(matches!(
            repo.guardar(nuevo_gasto(CuentaId(999), usd.clone(), fecha(2026, 3, 12), 500)),
            Err(ErrorFinanzas::Persistencia(_))
        ));

        // FK categoría inexistente
        let mut con_cat_invalida = nuevo_gasto(cta1, usd.clone(), fecha(2026, 3, 12), 500);
        con_cat_invalida.categoria_id = Some(CategoriaId(999));
        assert!(matches!(
            repo.guardar(con_cat_invalida),
            Err(ErrorFinanzas::Persistencia(_))
        ));

        // CHECK cuotas_totales > 0
        let mut cuotas_cero = nuevo_gasto(cta1, usd.clone(), fecha(2026, 3, 12), 500);
        cuotas_cero.cuotas_totales = Some(0);
        assert!(matches!(
            repo.guardar(cuotas_cero),
            Err(ErrorFinanzas::Persistencia(_))
        ));

        // ON DELETE SET NULL en movimiento_asociado_id
        let m1 = repo
            .guardar(nuevo_gasto(cta1, usd.clone(), fecha(2026, 3, 13), 1_000))
            .unwrap();
        let mut m2_nuevo = nuevo_gasto(cta1, usd.clone(), fecha(2026, 3, 13), 1_000);
        m2_nuevo.movimiento_asociado_id = Some(m1.id);
        let m2 = repo.guardar(m2_nuevo).unwrap();
        repo.eliminar(m1.id).unwrap();
        assert_eq!(repo.obtener(m2.id).unwrap().unwrap().movimiento_asociado_id, None);

        // ON DELETE RESTRICT en deuda_id
        let deuda = repo
            .guardar(nuevo_gasto(cta1, usd.clone(), fecha(2026, 3, 14), 10_000))
            .unwrap();
        let mut pago = nuevo_gasto(cta1, usd, fecha(2026, 3, 15), 5_000);
        pago.deuda_id = Some(deuda.id);
        repo.guardar(pago).unwrap();
        assert!(matches!(
            repo.eliminar(deuda.id),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }

    #[test]
    fn fila_a_movimiento_rechaza_cuotas_cero_o_fuera_de_rango() {
        let fila_con_cuotas = |cuotas: Option<i64>| -> FilaMovimiento {
            (
                1,
                "2026-03-15".into(),
                10_000,
                "USD".into(),
                2,
                1,
                None,
                "gasto".into(),
                "salida".into(),
                "Compra".into(),
                "pendiente".into(),
                None,
                None,
                cuotas,
            )
        };

        for invalido in [0, -1, i64::from(u16::MAX) + 1] {
            assert!(matches!(
                fila_a_movimiento(fila_con_cuotas(Some(invalido))),
                Err(ErrorFinanzas::Persistencia(_))
            ));
        }

        let valido = fila_a_movimiento(fila_con_cuotas(Some(3))).unwrap();
        assert_eq!(valido.cuotas_totales, Some(3));
    }
}
