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

    #[test]
    fn inicializar_esquema_crea_tablas_indice_fk_y_es_idempotente() {
        let conn = Connection::open_in_memory().unwrap();

        inicializar_esquema(&conn).unwrap();
        inicializar_esquema(&conn).unwrap();

        let fk_activo: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk_activo, 1);

        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap();
        let tablas: HashSet<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for (esperada, _) in ESQUEMA_REQUERIDO {
            assert!(tablas.contains(esperada), "falta tabla '{esperada}'");
        }

        let existe_indice: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'idx_movimientos_deuda_id')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(existe_indice, "debe existir idx_movimientos_deuda_id");
    }

    #[test]
    fn validar_esquema_acepta_valido_y_rechaza_tabla_o_columna_faltante() {
        let valida = Connection::open_in_memory().unwrap();
        inicializar_esquema(&valida).unwrap();
        assert_eq!(validar_esquema(&valida), Ok(()));

        // Falta tabla
        let sin_tablas = Connection::open_in_memory().unwrap();
        let err_tabla = validar_esquema(&sin_tablas).unwrap_err();
        assert!(matches!(
            err_tabla,
            ErrorFinanzas::Persistencia(ref msg) if msg.contains("monedas")
        ));

        // Falta columna requerida
        let sin_columna = Connection::open_in_memory().unwrap();
        sin_columna
            .execute_batch("CREATE TABLE monedas (codigo TEXT PRIMARY KEY);")
            .unwrap();
        let err_col = validar_esquema(&sin_columna).unwrap_err();
        assert!(matches!(
            err_col,
            ErrorFinanzas::Persistencia(ref msg) if msg.contains("monedas.decimales")
        ));
    }
}
