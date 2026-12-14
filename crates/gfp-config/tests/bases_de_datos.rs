use std::fs;

use gfp_config::DirectorioApp;
use tempfile::tempdir;

#[test]
fn acepta_nombres_unicode_sin_cortar_caracteres_al_buscar_la_extension() {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();

    for nombre in ["Años", "💰", "東京", "Café"] {
        let esperada = dir.carpeta_databases().join(format!("{nombre}.db"));
        for entrada in [nombre.to_owned(), format!("  {nombre}.DB  ")] {
            assert_eq!(dir.validar_ruta_database(&entrada).unwrap(), esperada);
        }
    }
}

#[test]
fn limita_el_nombre_por_caracteres_y_no_por_bytes() {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();

    let limite = "ñ".repeat(100);
    assert!(dir.validar_ruta_database(&format!("{limite}.db")).is_ok());
    assert!(dir.validar_ruta_database(&format!("{limite}ñ.db")).is_err());
}

#[test]
fn renombrar_no_deja_archivos_a_medias_si_falla_un_auxiliar() {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let carpeta = dir.carpeta_databases();
    let origen = carpeta.join("vieja.db");
    fs::write(&origen, b"base").unwrap();
    fs::write(carpeta.join("vieja.db-wal"), b"wal").unwrap();
    fs::write(carpeta.join("vieja.db-shm"), b"shm").unwrap();
    // Un directorio impide mover el segundo auxiliar incluso si el test corre como root.
    fs::create_dir(carpeta.join("nueva.db-shm")).unwrap();

    let resultado = dir.renombrar_database(&origen, "nueva");

    assert!(resultado.is_err(), "Se informó éxito: {resultado:?}");
    assert_eq!(fs::read(&origen).unwrap(), b"base");
    assert_eq!(fs::read(carpeta.join("vieja.db-wal")).unwrap(), b"wal");
    assert_eq!(fs::read(carpeta.join("vieja.db-shm")).unwrap(), b"shm");
    assert!(!carpeta.join("nueva.db").exists());
    assert!(!carpeta.join("nueva.db-wal").exists());
    assert!(carpeta.join("nueva.db-shm").is_dir());
}

#[test]
fn renombrar_no_sobrescribe_un_wal_preexistente_en_el_destino() {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let carpeta = dir.carpeta_databases();
    let origen = carpeta.join("vieja.db");
    fs::write(&origen, b"base").unwrap();
    fs::write(carpeta.join("vieja.db-wal"), b"original").unwrap();
    fs::write(carpeta.join("nueva.db-wal"), b"ajeno").unwrap();

    let resultado = dir.renombrar_database(&origen, "nueva");

    assert_eq!(fs::read(carpeta.join("nueva.db-wal")).unwrap(), b"ajeno");
    assert!(resultado.is_err());
    assert_eq!(fs::read(carpeta.join("vieja.db-wal")).unwrap(), b"original");
    assert!(origen.is_file());
    assert!(!carpeta.join("nueva.db").exists());
}
