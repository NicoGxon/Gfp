use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;

use flate2::Compression;
use flate2::write::GzEncoder;
use gfp_updater::{
    ActualizacionDisponible, ErrorActualizacion, ResultadoBusqueda, RutasEscritorio,
    buscar_actualizacion_desde, instalar_actualizacion_en, target_actual,
};
use sha2::{Digest, Sha256};
use tar::Builder;
use tempfile::tempdir;

fn sha256_hex(datos: &[u8]) -> String {
    let digest = Sha256::digest(datos);
    let mut salida = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut salida, "{b:02x}");
    }
    salida
}

fn crear_tarball(
    carpeta_raiz: &str,
    script_binario: Option<&str>,
    svg: Option<&str>,
    desktop_in: Option<&str>,
) -> Vec<u8> {
    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut builder = Builder::new(encoder);

    let mut agregar = |ruta: String, contenido: &[u8], modo: u32| {
        let mut header = tar::Header::new_gnu();
        header.set_size(contenido.len() as u64);
        header.set_mode(modo);
        header.set_cksum();
        builder.append_data(&mut header, ruta, contenido).unwrap();
    };

    if let Some(script) = script_binario {
        agregar(format!("{carpeta_raiz}/gfp"), script.as_bytes(), 0o755);
    }
    if let Some(icono) = svg {
        agregar(
            format!("{carpeta_raiz}/assets/desktop/gfp.svg"),
            icono.as_bytes(),
            0o644,
        );
    }
    if let Some(plantilla) = desktop_in {
        agregar(
            format!("{carpeta_raiz}/assets/desktop/gfp.desktop.in"),
            plantilla.as_bytes(),
            0o644,
        );
    }

    let encoder = builder.into_inner().unwrap();
    encoder.finish().unwrap()
}

fn crear_script_version(version: &str) -> String {
    format!(
        "#!/usr/bin/env sh\nif [ \"${{1:-}}\" = \"--version\" ]; then\n  printf 'gfp {version}\\n'\n  exit 0\nfi\nexit 0\n"
    )
}

fn iniciar_servidor_http(
    rutas: HashMap<String, (&'static str, Vec<u8>)>,
    peticiones_esperadas: usize,
) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let puerto = listener.local_addr().unwrap().port();
    let rutas = Arc::new(rutas);

    let handle = thread::spawn(move || {
        for _ in 0..peticiones_esperadas {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 4096];
            let leidos = stream.read(&mut buf).unwrap_or(0);
            let peticion = String::from_utf8_lossy(&buf[..leidos]);
            let ruta = peticion
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .unwrap_or("/");

            if let Some((content_type, cuerpo)) = rutas.get(ruta) {
                let cabecera = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    cuerpo.len()
                );
                let _ = stream.write_all(cabecera.as_bytes());
                let _ = stream.write_all(cuerpo);
            } else {
                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found",
                );
            }
            let _ = stream.flush();
        }
    });

    (format!("http://127.0.0.1:{puerto}"), handle)
}

fn manifiesto_json(
    version: &str,
    target: &str,
    url_descarga: &str,
    sha256: &str,
    size: usize,
) -> Vec<u8> {
    format!(
        r#"{{
  "schema_version": 1,
  "version": "{version}",
  "tag": "v{version}",
  "published_at": "2026-12-23T15:00:00Z",
  "notes_url": "https://github.com/NicoGxon/Gfp/releases/tag/v{version}",
  "platforms": {{
    "{target}": {{
      "archive": "gfp-{target}.tar.gz",
      "url": "{url_descarga}",
      "sha256": "{sha256}",
      "size": {size}
    }}
  }}
}}"#
    )
    .into_bytes()
}

fn escribir_binario_falso(ruta: &Path, version: &str) {
    fs::write(ruta, crear_script_version(version)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(ruta, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn ejecutar_version(ruta: &Path) -> String {
    let out = Command::new(ruta).arg("--version").output().unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[test]
fn flujo_completo_detecta_descarga_verifica_reemplaza_y_actualiza_escritorio() {
    let target = target_actual().expect("debe haber target soportado en Linux x86_64");
    let tmp = tempdir().unwrap();

    let binario = tmp.path().join("gfp");
    escribir_binario_falso(&binario, "0.1.1");
    assert_eq!(ejecutar_version(&binario), "gfp 0.1.1");

    let icono_dest = tmp.path().join("gfp.svg");
    let desktop_dest = tmp.path().join("gfp.desktop");
    fs::write(&icono_dest, "<svg>viejo</svg>").unwrap();
    fs::write(&desktop_dest, "[Desktop Entry]\nExec=/viejo/gfp\n").unwrap();

    let tarball = crear_tarball(
        &format!("gfp-{target}"),
        Some(&crear_script_version("0.2.0")),
        Some("<svg>nuevo</svg>"),
        Some("[Desktop Entry]\nExec=@EXEC@\n"),
    );
    let sha = sha256_hex(&tarball);

    let (base_url, handle) = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let puerto_real = listener.local_addr().unwrap().port();
        let base = format!("http://127.0.0.1:{puerto_real}");
        let url_tar = format!("{base}/gfp.tar.gz");
        let mut rutas: HashMap<String, (&'static str, Vec<u8>)> = HashMap::new();
        rutas.insert(
            "/latest.json".into(),
            (
                "application/json",
                manifiesto_json("0.2.0", target, &url_tar, &sha, tarball.len()),
            ),
        );
        rutas.insert(
            "/gfp.tar.gz".into(),
            ("application/gzip", tarball.clone()),
        );
        let rutas = Arc::new(rutas);
        let handle = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let leidos = stream.read(&mut buf).unwrap_or(0);
                let peticion = String::from_utf8_lossy(&buf[..leidos]);
                let ruta = peticion
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (ct, body) = rutas.get(ruta).unwrap();
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(header.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
                stream.flush().unwrap();
            }
        });
        (base, handle)
    };

    let resultado = buscar_actualizacion_desde(
        "0.1.1",
        &format!("{base_url}/latest.json"),
        Some(&binario),
    )
    .unwrap();

    let info = match resultado {
        ResultadoBusqueda::Disponible(info) => info,
        ResultadoBusqueda::Actualizado => panic!("debería detectar versión 0.2.0"),
    };
    assert_eq!(info.version, "0.2.0");
    assert_eq!(info.tag, "v0.2.0");

    let rutas_escritorio = RutasEscritorio {
        icono_svg: icono_dest.clone(),
        entrada_desktop: desktop_dest.clone(),
    };
    let instalacion =
        instalar_actualizacion_en(&info, &binario, Some(&rutas_escritorio)).unwrap();
    handle.join().unwrap();

    assert_eq!(instalacion.version_instalada, "0.2.0");
    assert!(instalacion.recursos_escritorio_actualizados);
    assert_eq!(ejecutar_version(&binario), "gfp 0.2.0");
    assert_eq!(fs::read_to_string(&icono_dest).unwrap(), "<svg>nuevo</svg>");
    assert_eq!(
        fs::read_to_string(&desktop_dest).unwrap(),
        format!("[Desktop Entry]\nExec={}\n", instalacion.ruta_binario.display())
    );

    // No deben quedar temporales en el directorio del binario.
    let temporales: Vec<_> = fs::read_dir(tmp.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".gfp"))
        .collect();
    assert!(temporales.is_empty(), "quedaron temporales: {temporales:?}");
}

#[test]
fn devuelve_actualizado_cuando_la_version_remota_es_igual_o_menor() {
    let target = target_actual().unwrap();
    let sha = "a".repeat(64);
    let mut rutas = HashMap::new();
    rutas.insert(
        "/latest.json".into(),
        (
            "application/json",
            manifiesto_json(
                "0.1.1",
                target,
                "https://github.com/NicoGxon/Gfp/releases/download/v0.1.1/gfp.tar.gz",
                &sha,
                1024,
            ),
        ),
    );
    let (base_url, handle) = iniciar_servidor_http(rutas, 2);

    let igual = buscar_actualizacion_desde("0.1.1", &format!("{base_url}/latest.json"), None)
        .unwrap();
    let superior = buscar_actualizacion_desde("0.2.0", &format!("{base_url}/latest.json"), None)
        .unwrap();
    handle.join().unwrap();

    assert_eq!(igual, ResultadoBusqueda::Actualizado);
    assert_eq!(superior, ResultadoBusqueda::Actualizado);
}

#[test]
fn rechaza_sha256_corrupto_y_conserva_el_binario_anterior() {
    let target = target_actual().unwrap();
    let tmp = tempdir().unwrap();
    let binario = tmp.path().join("gfp");
    escribir_binario_falso(&binario, "0.1.1");

    let tarball = crear_tarball(
        &format!("gfp-{target}"),
        Some(&crear_script_version("0.2.0")),
        None,
        None,
    );

    let mut rutas = HashMap::new();
    rutas.insert("/gfp.tar.gz".into(), ("application/gzip", tarball.clone()));
    let (base_url, handle) = iniciar_servidor_http(rutas, 1);

    let info = ActualizacionDisponible {
        version: "0.2.0".into(),
        tag: "v0.2.0".into(),
        url_descarga: format!("{base_url}/gfp.tar.gz"),
        sha256: "0".repeat(64),
        tamano_bytes: Some(tarball.len() as u64),
        url_notas: None,
        origen_local_permitido: true,
    };

    let err = instalar_actualizacion_en(&info, &binario, None).unwrap_err();
    handle.join().unwrap();

    assert!(matches!(err, ErrorActualizacion::IntegridadInvalida { .. }));
    assert_eq!(ejecutar_version(&binario), "gfp 0.1.1");
}

#[test]
fn rechaza_binario_con_version_inconsistente_y_conserva_el_anterior() {
    let target = target_actual().unwrap();
    let tmp = tempdir().unwrap();
    let binario = tmp.path().join("gfp");
    escribir_binario_falso(&binario, "0.1.1");

    let tarball = crear_tarball(
        &format!("gfp-{target}"),
        Some(&crear_script_version("0.9.9")),
        None,
        None,
    );
    let sha = sha256_hex(&tarball);

    let mut rutas = HashMap::new();
    rutas.insert("/gfp.tar.gz".into(), ("application/gzip", tarball.clone()));
    let (base_url, handle) = iniciar_servidor_http(rutas, 1);

    let info = ActualizacionDisponible {
        version: "0.2.0".into(),
        tag: "v0.2.0".into(),
        url_descarga: format!("{base_url}/gfp.tar.gz"),
        sha256: sha,
        tamano_bytes: Some(tarball.len() as u64),
        url_notas: None,
        origen_local_permitido: true,
    };

    let err = instalar_actualizacion_en(&info, &binario, None).unwrap_err();
    handle.join().unwrap();

    assert!(matches!(err, ErrorActualizacion::VerificacionBinario(_)));
    assert_eq!(ejecutar_version(&binario), "gfp 0.1.1");
}

#[test]
fn rechaza_paquete_sin_binario_gfp() {
    let target = target_actual().unwrap();
    let tmp = tempdir().unwrap();
    let binario = tmp.path().join("gfp");
    escribir_binario_falso(&binario, "0.1.1");

    let tarball = crear_tarball(&format!("gfp-{target}"), None, Some("<svg/>"), None);
    let sha = sha256_hex(&tarball);

    let mut rutas = HashMap::new();
    rutas.insert("/gfp.tar.gz".into(), ("application/gzip", tarball.clone()));
    let (base_url, handle) = iniciar_servidor_http(rutas, 1);

    let info = ActualizacionDisponible {
        version: "0.2.0".into(),
        tag: "v0.2.0".into(),
        url_descarga: format!("{base_url}/gfp.tar.gz"),
        sha256: sha,
        tamano_bytes: Some(tarball.len() as u64),
        url_notas: None,
        origen_local_permitido: true,
    };

    let err = instalar_actualizacion_en(&info, &binario, None).unwrap_err();
    handle.join().unwrap();

    assert!(matches!(err, ErrorActualizacion::Extraccion(_)));
    assert_eq!(ejecutar_version(&binario), "gfp 0.1.1");
}

#[test]
fn rechaza_url_no_oficial_en_manifiesto_y_en_instalacion() {
    let target = target_actual().unwrap();
    let sha = "b".repeat(64);
    let mut rutas = HashMap::new();
    rutas.insert(
        "/latest.json".into(),
        (
            "application/json",
            manifiesto_json(
                "0.2.0",
                target,
                "https://malicioso.example/gfp.tar.gz",
                &sha,
                1024,
            ),
        ),
    );
    let (base_url, handle) = iniciar_servidor_http(rutas, 1);

    let err = buscar_actualizacion_desde("0.1.1", &format!("{base_url}/latest.json"), None)
        .unwrap_err();
    handle.join().unwrap();
    assert!(matches!(err, ErrorActualizacion::UrlNoPermitida(_)));

    let tmp = tempdir().unwrap();
    let binario = tmp.path().join("gfp");
    escribir_binario_falso(&binario, "0.1.1");
    let info_insegura = ActualizacionDisponible {
        version: "0.2.0".into(),
        tag: "v0.2.0".into(),
        url_descarga: "http://127.0.0.1:9999/gfp.tar.gz".into(),
        sha256: sha,
        tamano_bytes: Some(1024),
        url_notas: None,
        origen_local_permitido: false,
    };
    let err = instalar_actualizacion_en(&info_insegura, &binario, None).unwrap_err();
    assert!(matches!(err, ErrorActualizacion::UrlNoPermitida(_)));
}

#[test]
fn manifiesto_generado_por_script_de_release_es_compatible_con_gfp_updater() {
    let target = target_actual().unwrap();
    let tmp = tempdir().unwrap();
    let tarball_path = tmp.path().join(format!("gfp-{target}.tar.gz"));
    let tarball = crear_tarball(
        &format!("gfp-{target}"),
        Some(&crear_script_version("0.2.0")),
        None,
        None,
    );
    fs::write(&tarball_path, &tarball).unwrap();
    let sha = sha256_hex(&tarball);
    let manifest_path = tmp.path().join("latest.json");

    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let script = raiz.join("scripts").join("generar-manifiesto.sh");

    let status = Command::new("bash")
        .arg(&script)
        .args([
            "--version",
            "0.2.0",
            "--tag",
            "v0.2.0",
            "--repo",
            "NicoGxon/Gfp",
            "--target",
            target,
            "--archive",
            tarball_path.to_str().unwrap(),
            "--sha256",
            &sha,
            "--output",
            manifest_path.to_str().unwrap(),
        ])
        .status()
        .expect("debe ejecutar scripts/generar-manifiesto.sh");
    assert!(status.success(), "generar-manifiesto.sh falló");

    let json = fs::read(&manifest_path).unwrap();
    let mut rutas = HashMap::new();
    rutas.insert("/latest.json".into(), ("application/json", json));
    let (base_url, handle) = iniciar_servidor_http(rutas, 1);

    let resultado = buscar_actualizacion_desde("0.1.1", &format!("{base_url}/latest.json"), None)
        .expect("el manifiesto generado por release debe ser válido para gfp-updater");
    handle.join().unwrap();

    let ResultadoBusqueda::Disponible(info) = resultado else {
        panic!("debería detectar actualización v0.2.0");
    };
    assert_eq!(info.version, "0.2.0");
    assert_eq!(info.tag, "v0.2.0");
    assert_eq!(info.sha256, sha);
    assert_eq!(info.tamano_bytes, Some(tarball.len() as u64));
    assert_eq!(
        info.url_descarga,
        format!("https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp-{target}.tar.gz")
    );
}
