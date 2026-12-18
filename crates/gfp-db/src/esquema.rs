use std::collections::HashSet;

use gfp_dominio::errores::ErrorFinanzas;
use rusqlite::Connection;

const ESQUEMA_REQUERIDO: [(&str, &[&str]); 5] = [
    ("monedas", &["codigo", "decimales"]),
    ("categorias", &["id", "nombre", "tipo"]),
    ("cuentas", &["id", "nombre", "tipo", "moneda_codigo", "saldo"]),
    (
        "movimientos",
        &[
            "id",
            "fecha",
            "monto",
            "moneda_codigo",
            "cuenta_id",
            "categoria_id",
            "transaccion",
            "tipo",
            "descripcion",
            "estado",
            "movimiento_asociado_id",
            "deuda_id",
            "cuotas_totales",
        ],
    ),
    (
        "presupuestos",
        &[
            "id",
            "anio",
            "mes",
            "categoria_id",
            "moneda_codigo",
            "monto",
        ],
    ),
];

const DDL_ESQUEMA: &str = "
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS monedas (
    codigo TEXT PRIMARY KEY,
    decimales INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS categorias (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    tipo TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cuentas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    tipo TEXT NOT NULL,
    moneda_codigo TEXT NOT NULL REFERENCES monedas(codigo),
    saldo INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS movimientos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    fecha TEXT NOT NULL,
    monto INTEGER NOT NULL,
    moneda_codigo TEXT NOT NULL REFERENCES monedas(codigo),
    cuenta_id INTEGER NOT NULL REFERENCES cuentas(id),
    categoria_id INTEGER REFERENCES categorias(id),
    transaccion TEXT NOT NULL,
    tipo TEXT NOT NULL,
    descripcion TEXT NOT NULL,
    estado TEXT NOT NULL,
    movimiento_asociado_id INTEGER REFERENCES movimientos(id) ON DELETE SET NULL,
    deuda_id INTEGER REFERENCES movimientos(id) ON DELETE RESTRICT,
    cuotas_totales INTEGER CHECK (cuotas_totales IS NULL OR cuotas_totales > 0)
);

CREATE INDEX IF NOT EXISTS idx_movimientos_deuda_id ON movimientos(deuda_id);

CREATE TABLE IF NOT EXISTS presupuestos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    anio INTEGER NOT NULL,
    mes INTEGER NOT NULL CHECK (mes BETWEEN 1 AND 12),
    categoria_id INTEGER NOT NULL REFERENCES categorias(id),
    moneda_codigo TEXT NOT NULL REFERENCES monedas(codigo),
    monto INTEGER NOT NULL CHECK (monto > 0),
    UNIQUE (anio, mes, categoria_id, moneda_codigo)
);
";

pub fn inicializar_esquema(conn: &Connection) -> Result<(), ErrorFinanzas> {
    conn.execute_batch(DDL_ESQUEMA)
        .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;
    tracing::debug!("Esquema SQLite inicializado");
    Ok(())
}

/// Valida de solo lectura que una base de datos existente contenga las tablas y columnas
/// esperadas por GFP, sin ejecutar DDL ni modificar el archivo en disco.
pub fn validar_esquema(conn: &Connection) -> Result<(), ErrorFinanzas> {
    for (tabla, columnas_requeridas) in ESQUEMA_REQUERIDO {
        let existe: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [tabla],
                |row| row.get(0),
            )
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;

        if !existe {
            tracing::debug!(tabla, "Esquema SQLite incompatible: falta tabla requerida");
            return Err(ErrorFinanzas::Persistencia(format!(
                "La base de datos no tiene un esquema compatible con GFP (falta la tabla '{tabla}')."
            )));
        }

        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({tabla})"))
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;
        let columnas: HashSet<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?
            .collect::<Result<_, _>>()
            .map_err(|err| ErrorFinanzas::Persistencia(err.to_string()))?;

        for columna in columnas_requeridas {
            if !columnas.contains(*columna) {
                tracing::debug!(
                    tabla,
                    columna,
                    "Esquema SQLite incompatible: falta columna requerida"
                );
                return Err(ErrorFinanzas::Persistencia(format!(
                    "La base de datos no tiene un esquema compatible con GFP (falta '{tabla}.{columna}')."
                )));
            }
        }
    }
    tracing::debug!("Esquema SQLite validado correctamente");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn crea_tablas_monedas_categorias_cuentas_y_movimientos() {
        let conn = Connection::open_in_memory().expect("No se pudo abrir SQLite en memoria");

        inicializar_esquema(&conn).expect("La inicialización del esquema debería tener éxito");

        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .expect("Error al preparar consulta de tablas");
        let tablas: HashSet<String> = stmt
            .query_map([], |row| row.get(0))
            .expect("Error al consultar tablas")
            .map(|r| r.expect("Error al leer nombre de tabla"))
            .collect();

        assert!(tablas.contains("monedas"), "Debe existir la tabla 'monedas'");
        assert!(
            tablas.contains("categorias"),
            "Debe existir la tabla 'categorias'"
        );
        assert!(tablas.contains("cuentas"), "Debe existir la tabla 'cuentas'");
        assert!(
            tablas.contains("movimientos"),
            "Debe existir la tabla 'movimientos'"
        );
        assert!(
            tablas.contains("presupuestos"),
            "Debe existir la tabla 'presupuestos'"
        );
    }

    #[test]
    fn activa_pragma_foreign_keys() {
        let conn = Connection::open_in_memory().expect("No se pudo abrir SQLite en memoria");

        inicializar_esquema(&conn).expect("La inicialización del esquema debería tener éxito");

        let fk_activo: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .expect("Error al consultar PRAGMA foreign_keys");

        assert_eq!(fk_activo, 1, "PRAGMA foreign_keys debe estar activo (ON)");
    }

    #[test]
    fn inicializacion_es_idempotente() {
        let conn = Connection::open_in_memory().expect("No se pudo abrir SQLite en memoria");

        inicializar_esquema(&conn).expect("Primera inicialización debe tener éxito");
        inicializar_esquema(&conn).expect("Segunda inicialización debe ser idempotente");

        let conteo_tablas: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('monedas', 'categorias', 'cuentas', 'movimientos', 'presupuestos')",
                [],
                |row| row.get(0),
            )
            .expect("Error al contar tablas");

        assert_eq!(conteo_tablas, 5);
    }
}
