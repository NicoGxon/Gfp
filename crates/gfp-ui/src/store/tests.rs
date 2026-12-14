use std::{fs, path::Path};

use gfp_config::{Configuracion, DirectorioApp};
use gpui_kit::{AppContext, Entity, TestAppContext};
use rusqlite::{Connection, OpenFlags};
use tempfile::tempdir;

use super::AppStore;

fn abrir_store(raiz: &Path, cx: &mut TestAppContext) -> (DirectorioApp, Entity<AppStore>) {
    let dir = DirectorioApp::desde_raiz(raiz.to_owned()).unwrap();
    let config = Configuracion::cargar(&dir).unwrap();
    let ruta = dir.db_por_defecto();
    let store = AppStore::abrir(dir.clone(), config, ruta.to_str().unwrap()).unwrap();
    (dir, cx.new(|_| store))
}

// Comprobar en disco sin pasar por la caché ni crear una base si la ruta no existe.
fn monedas_en_disco(ruta: &Path) -> Vec<String> {
    let conn = Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut consulta = conn
        .prepare("SELECT codigo FROM monedas ORDER BY codigo")
        .unwrap();
    consulta
        .query_map([], |fila| fila.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[gpui_kit::test]
fn renombrar_activa_conserva_los_datos_y_persiste_la_nueva_ruta(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();
    let destino = dir.ruta_database("negocio");

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        assert_eq!(
            s.renombrar_base_datos(&origen, "negocio", cx).unwrap(),
            destino
        );
        assert!(s.es_base_datos_activa(&destino));
        s.crear_moneda("USD".into(), 2, cx).unwrap();
    });

    assert!(!origen.exists());
    assert_eq!(monedas_en_disco(&destino), ["COP", "USD"]);
    let config = Configuracion::cargar(&dir).unwrap();
    assert_eq!(config.base_datos_activa.as_deref(), Some("negocio.db"));
}

#[gpui_kit::test]
fn renombrar_revierte_y_reconecta_si_falla_guardar_configuracion(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();
    // El TOML ilegible impide persistir la selección sin depender de permisos del SO.
    fs::write(dir.archivo_config(), "[incompleto").unwrap();

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        assert!(s.renombrar_base_datos(&origen, "negocio", cx).is_err());
        assert!(s.es_base_datos_activa(&origen));
        s.crear_moneda("USD".into(), 2, cx).unwrap();
    });

    assert_eq!(monedas_en_disco(&origen), ["COP", "USD"]);
    assert!(!dir.ruta_database("negocio").exists());
    assert_eq!(
        fs::read_to_string(dir.archivo_config()).unwrap(),
        "[incompleto"
    );
}

#[gpui_kit::test]
fn renombrar_bloquea_escrituras_si_no_se_puede_restaurar_la_conexion(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();
    // Simular daño externo: ni el destino ni el original se podrán reabrir como SQLite.
    fs::write(&origen, b"archivo corrupto").unwrap();

    store.update(cx, |s, cx| {
        assert!(s.renombrar_base_datos(&origen, "negocio", cx).is_err());
        assert!(
            s.crear_moneda("USD".into(), 2, cx).is_err(),
            "No se debe confirmar una escritura en una base temporal"
        );
    });
    assert_eq!(fs::read(&origen).unwrap(), b"archivo corrupto");
}

#[gpui_kit::test]
fn crear_no_sobrescribe_una_base_existente_ni_cambia_la_activa(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let existente = dir.ruta_database("negocio");
    fs::write(&existente, b"contenido existente").unwrap();

    store.update(cx, |s, cx| {
        assert!(s.crear_base_datos("negocio", cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
    });
    assert_eq!(fs::read(existente).unwrap(), b"contenido existente");
}

#[gpui_kit::test]
fn crear_descarta_el_archivo_nuevo_si_falla_guardar_configuracion(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    fs::write(dir.archivo_config(), "[incompleto").unwrap();

    store.update(cx, |s, cx| {
        assert!(s.crear_base_datos("negocio", cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
        s.crear_moneda("COP".into(), 0, cx).unwrap();
    });
    assert!(!dir.ruta_database("negocio").exists());
    assert_eq!(monedas_en_disco(&dir.db_por_defecto()), ["COP"]);
}

#[gpui_kit::test]
fn activar_no_crea_una_base_que_ya_no_existe(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let ausente = dir.ruta_database("ausente");

    store.update(cx, |s, cx| {
        assert!(s.cambiar_base_datos(ausente.clone(), cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
    });
    assert!(!ausente.exists());
}

#[gpui_kit::test]
fn activar_rechaza_un_esquema_incompatible_sin_modificarlo(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let candidata = dir.ruta_database("incompatible");
    Connection::open(&candidata)
        .unwrap()
        .execute_batch("CREATE TABLE monedas (nombre TEXT);")
        .unwrap();
    let antes = fs::read(&candidata).unwrap();

    store.update(cx, |s, cx| {
        assert!(s.cambiar_base_datos(candidata.clone(), cx).is_err());
        assert!(s.es_base_datos_activa(&dir.db_por_defecto()));
    });
    assert!(
        fs::read(&candidata).unwrap() == antes,
        "Una activación fallida no debe alterar el esquema de la candidata"
    );
}

#[gpui_kit::test]
fn respaldar_inactiva_no_inicializa_el_esquema_en_el_original(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.ruta_database("externa");
    Connection::open(&origen)
        .unwrap()
        .execute_batch(
            "CREATE TABLE ejemplo (id INTEGER PRIMARY KEY); INSERT INTO ejemplo VALUES (7);",
        )
        .unwrap();
    let antes = fs::read(&origen).unwrap();

    let copia = store
        .update(cx, |s, cx| s.respaldar_base_datos(&origen, "respaldo", cx))
        .unwrap();

    assert!(
        fs::read(&origen).unwrap() == antes,
        "El respaldo modificó el archivo de origen"
    );
    let conn = Connection::open_with_flags(copia, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let id: i64 = conn
        .query_row("SELECT id FROM ejemplo", [], |fila| fila.get(0))
        .unwrap();
    assert_eq!(id, 7);
}

#[gpui_kit::test]
fn respaldar_inactiva_copia_la_base_elegida_sin_activarla(cx: &mut TestAppContext) {
    let tmp = tempdir().unwrap();
    let (dir, store) = abrir_store(tmp.path(), cx);
    let origen = dir.db_por_defecto();

    store.update(cx, |s, cx| {
        s.crear_moneda("COP".into(), 0, cx).unwrap();
        let activa = s.crear_base_datos("negocio", cx).unwrap();
        s.crear_moneda("USD".into(), 2, cx).unwrap();
        let copia = s.respaldar_base_datos(&origen, "respaldo", cx).unwrap();
        assert!(s.es_base_datos_activa(&activa));
        assert_eq!(monedas_en_disco(&copia), ["COP"]);
        assert_eq!(monedas_en_disco(&activa), ["USD"]);
    });
}
