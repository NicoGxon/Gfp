use std::fs;

use gfp_config::{AparienciaConfig, Configuracion, DirectorioApp, Preferencias};
use tempfile::tempdir;

#[test]
fn ciclo_base_datos_gestionada_y_renombrado_actualiza_configuracion() {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();

    // Crear BD gestionada + preferencia personalizada en config.toml
    let origen = dir.validar_ruta_database("Personal").unwrap();
    fs::write(&origen, b"sqlite").unwrap();
    fs::write(dir.carpeta_databases().join("Personal.db-wal"), b"wal").unwrap();

    let mut cfg = Configuracion::cargar(&dir).unwrap();
    cfg.guardar_preferencias(
        &dir,
        Preferencias {
            apariencia: AparienciaConfig {
                tema: "Nord".into(),
                ..Default::default()
            },
            ..cfg.preferencias()
        },
    )
    .unwrap();
    cfg.guardar_base_datos_activa(&dir, Some(dir.nombre_database_para_config(&origen)))
        .unwrap();

    // Releer config y resolver ruta activa
    let recargada = Configuracion::cargar(&dir).unwrap();
    assert_eq!(recargada.base_datos_activa.as_deref(), Some("Personal.db"));
    assert_eq!(
        dir.resolver_base_datos_activa(recargada.base_datos_activa.as_deref()),
        Some(origen.clone())
    );

    // Renombrar BD gestionada y actualizar config.toml sin perder el tema
    let destino = dir.renombrar_database(&origen, "Finanzas 2026").unwrap();
    cfg.guardar_base_datos_activa(&dir, Some(dir.nombre_database_para_config(&destino)))
        .unwrap();

    let final_cfg = Configuracion::cargar(&dir).unwrap();
    assert_eq!(final_cfg.apariencia.tema, "Nord");
    assert_eq!(
        final_cfg.base_datos_activa.as_deref(),
        Some("Finanzas 2026.db")
    );
    assert_eq!(
        dir.resolver_base_datos_activa(final_cfg.base_datos_activa.as_deref()),
        Some(destino)
    );
}

#[test]
fn base_datos_externa_en_configuracion_se_resuelve_hasta_que_desaparece() {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().join("app")).unwrap();
    let externa = tmp.path().join("compartida.db");
    fs::write(&externa, b"sqlite").unwrap();

    let mut cfg = Configuracion::cargar(&dir).unwrap();
    let valor_config = dir.nombre_database_para_config(&externa);
    assert_eq!(valor_config, externa.to_string_lossy());

    cfg.guardar_base_datos_activa(&dir, Some(valor_config))
        .unwrap();
    let recargada = Configuracion::cargar(&dir).unwrap();
    assert_eq!(
        dir.resolver_base_datos_activa(recargada.base_datos_activa.as_deref()),
        Some(externa.clone())
    );

    fs::remove_file(&externa).unwrap();
    assert_eq!(
        dir.resolver_base_datos_activa(recargada.base_datos_activa.as_deref()),
        None
    );
}
