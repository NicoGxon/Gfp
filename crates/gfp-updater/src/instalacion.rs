use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use flate2::read::GzDecoder;
use tar::Archive;

use crate::error::ErrorActualizacion;

const TAMANO_MAXIMO_BINARIO_BYTES: u64 = 256 * 1024 * 1024;
const TAMANO_MAXIMO_RECURSO_ESCRITORIO_BYTES: u64 = 4 * 1024 * 1024;

static CONTADOR_TEMPORAL: AtomicU64 = AtomicU64::new(0);

/// Rutas de integración de escritorio Linux (icono SVG y entrada `.desktop`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RutasEscritorio {
    pub icono_svg: PathBuf,
    pub entrada_desktop: PathBuf,
}

impl RutasEscritorio {
    /// Resuelve las rutas XDG estándar (`~/.local/share/...`) usadas por `install.sh`.
    pub fn xdg_actual() -> Option<Self> {
        let data_dir = env::var("XDG_DATA_HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var("HOME")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
            })?;

        Some(Self {
            icono_svg: data_dir
                .join("icons")
                .join("hicolor")
                .join("scalable")
                .join("apps")
                .join("gfp.svg"),
            entrada_desktop: data_dir.join("applications").join("gfp.desktop"),
        })
    }
}

/// Resultado de una instalación exitosa lista para reiniciar el proceso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoInstalacion {
    pub version_instalada: String,
    pub ruta_binario: PathBuf,
    pub recursos_escritorio_actualizados: bool,
}

pub struct PaqueteExtraido {
    pub binario: PathBuf,
    pub icono_svg: Option<PathBuf>,
    pub plantilla_desktop: Option<PathBuf>,
}

struct GuardiaArchivoTemporal {
    ruta: Option<PathBuf>,
}

impl GuardiaArchivoTemporal {
    fn nuevo(ruta: PathBuf) -> Self {
        Self { ruta: Some(ruta) }
    }

    fn desarmar(&mut self) {
        self.ruta = None;
    }
}

impl Drop for GuardiaArchivoTemporal {
    fn drop(&mut self) {
        if let Some(ruta) = &self.ruta {
            let _ = fs::remove_file(ruta);
        }
    }
}

pub struct GuardiaDirectorioTemporal {
    ruta: PathBuf,
}

impl Drop for GuardiaDirectorioTemporal {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.ruta);
    }
}

fn crear_archivo_temporal_en(
    padre: &Path,
    prefijo: &str,
) -> io::Result<(File, PathBuf, GuardiaArchivoTemporal)> {
    let pid = std::process::id();
    for _ in 0..100 {
        let seq = CONTADOR_TEMPORAL.fetch_add(1, Ordering::Relaxed);
        let ruta = padre.join(format!("{prefijo}.{pid}.{seq}.tmp"));
        match OpenOptions::new().write(true).create_new(true).open(&ruta) {
            Ok(archivo) => {
                let guardia = GuardiaArchivoTemporal::nuevo(ruta.clone());
                return Ok((archivo, ruta, guardia));
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("no se pudo reservar un archivo temporal único en '{}'", padre.display()),
    ))
}

/// Crea un directorio temporal dentro de `padre` (mismo filesystem) con limpieza automática al salir.
pub fn crear_staging_en(
    padre: &Path,
) -> Result<(PathBuf, GuardiaDirectorioTemporal), ErrorActualizacion> {
    let pid = std::process::id();
    for _ in 0..100 {
        let seq = CONTADOR_TEMPORAL.fetch_add(1, Ordering::Relaxed);
        let nombre = format!(".gfp-update-stage-{pid}-{seq}");
        let ruta = padre.join(nombre);
        match fs::create_dir(&ruta) {
            Ok(()) => {
                let ruta_guardia = ruta.clone();
                return Ok((ruta, GuardiaDirectorioTemporal { ruta: ruta_guardia }));
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(ErrorActualizacion::SistemaArchivos(format!(
                    "no se pudo crear directorio temporal en '{}': {err}",
                    padre.display()
                )));
            }
        }
    }
    Err(ErrorActualizacion::SistemaArchivos(format!(
        "no se pudo reservar un directorio temporal único en '{}'",
        padre.display()
    )))
}

/// Comprueba si el directorio contenedor de `destino` permite reemplazo atómico por el usuario actual.
pub fn verificar_destino_actualizable(destino: &Path) -> Result<PathBuf, ErrorActualizacion> {
    let canonica = fs::canonicalize(destino).unwrap_or_else(|_| destino.to_path_buf());
    let Some(padre) = canonica.parent() else {
        return Err(ErrorActualizacion::SinPermisosEscritura(canonica));
    };

    match crear_archivo_temporal_en(padre, ".gfp.perm") {
        Ok((_archivo, _ruta, _guardia)) => Ok(canonica),
        Err(_) => Err(ErrorActualizacion::SinPermisosEscritura(canonica)),
    }
}

/// Extrae el binario `gfp` y los recursos de escritorio desde un `.tar.gz` oficial.
pub fn extraer_paquete_tar_gz(
    tarball: &Path,
    carpeta_destino: &Path,
) -> Result<PaqueteExtraido, ErrorActualizacion> {
    extraer_paquete_tar_gz_con_limites(
        tarball,
        carpeta_destino,
        TAMANO_MAXIMO_BINARIO_BYTES,
        TAMANO_MAXIMO_RECURSO_ESCRITORIO_BYTES,
    )
}

fn extraer_paquete_tar_gz_con_limites(
    tarball: &Path,
    carpeta_destino: &Path,
    max_binario_bytes: u64,
    max_recurso_bytes: u64,
) -> Result<PaqueteExtraido, ErrorActualizacion> {
    let archivo = File::open(tarball).map_err(|err| {
        ErrorActualizacion::Extraccion(format!("no se pudo abrir '{}': {err}", tarball.display()))
    })?;
    let mut archive = Archive::new(GzDecoder::new(archivo));

    let mut binario: Option<PathBuf> = None;
    let mut icono_svg: Option<PathBuf> = None;
    let mut plantilla_desktop: Option<PathBuf> = None;

    let entradas = archive.entries().map_err(|err| {
        ErrorActualizacion::Extraccion(format!("archivo tar.gz corrupto: {err}"))
    })?;

    for entrada_res in entradas {
        let mut entrada = entrada_res.map_err(|err| {
            ErrorActualizacion::Extraccion(format!("error leyendo entrada tar: {err}"))
        })?;
        if !entrada.header().entry_type().is_file() {
            continue;
        }
        let ruta_rel = entrada
            .path()
            .map_err(|err| ErrorActualizacion::Extraccion(err.to_string()))?
            .into_owned();

        if !es_ruta_relativa_segura(&ruta_rel) {
            return Err(ErrorActualizacion::Extraccion(format!(
                "ruta insegura dentro del paquete: '{}'",
                ruta_rel.display()
            )));
        }

        let componentes: Vec<&str> = ruta_rel
            .components()
            .filter_map(|c| match c {
                Component::Normal(os) => os.to_str(),
                _ => None,
            })
            .collect();

        let destino_y_limite = match componentes.as_slice() {
            ["gfp"] | [_, "gfp"] => {
                if binario.is_some() {
                    return Err(ErrorActualizacion::Extraccion(
                        "el paquete contiene múltiples entradas para el binario 'gfp'".into(),
                    ));
                }
                let dst = carpeta_destino.join("gfp");
                binario = Some(dst.clone());
                Some((dst, max_binario_bytes))
            }
            ["assets", "desktop", "gfp.svg"] | [_, "assets", "desktop", "gfp.svg"] => {
                if icono_svg.is_some() {
                    return Err(ErrorActualizacion::Extraccion(
                        "el paquete contiene múltiples entradas para 'gfp.svg'".into(),
                    ));
                }
                let dst = carpeta_destino.join("gfp.svg");
                icono_svg = Some(dst.clone());
                Some((dst, max_recurso_bytes))
            }
            ["assets", "desktop", "gfp.desktop.in"]
            | [_, "assets", "desktop", "gfp.desktop.in"] => {
                if plantilla_desktop.is_some() {
                    return Err(ErrorActualizacion::Extraccion(
                        "el paquete contiene múltiples entradas para 'gfp.desktop.in'".into(),
                    ));
                }
                let dst = carpeta_destino.join("gfp.desktop.in");
                plantilla_desktop = Some(dst.clone());
                Some((dst, max_recurso_bytes))
            }
            _ => None,
        };

        if let Some((dst, limite_bytes)) = destino_y_limite {
            extraer_entrada_acotada(&mut entrada, &ruta_rel, &dst, limite_bytes)?;
        }
    }

    let binario = binario.ok_or_else(|| {
        ErrorActualizacion::Extraccion("el paquete no contiene el binario 'gfp'".into())
    })?;

    establecer_permisos(&binario, 0o755)?;

    Ok(PaqueteExtraido {
        binario,
        icono_svg,
        plantilla_desktop,
    })
}

fn extraer_entrada_acotada(
    entrada: &mut impl Read,
    ruta_rel: &Path,
    destino: &Path,
    limite_bytes: u64,
) -> Result<(), ErrorActualizacion> {
    let mut salida = File::create(destino).map_err(|err| {
        ErrorActualizacion::Extraccion(format!(
            "no se pudo crear '{}': {err}",
            destino.display()
        ))
    })?;
    let mut lector_acotado = entrada.take(limite_bytes.saturating_add(1));
    let escritos = io::copy(&mut lector_acotado, &mut salida).map_err(|err| {
        ErrorActualizacion::Extraccion(format!(
            "error extrayendo '{}': {err}",
            ruta_rel.display()
        ))
    })?;

    if escritos > limite_bytes {
        let _ = fs::remove_file(destino);
        return Err(ErrorActualizacion::Extraccion(format!(
            "la entrada '{}' supera el tamaño máximo descomprimido ({limite_bytes} bytes)",
            ruta_rel.display()
        )));
    }

    salida
        .flush()
        .and_then(|()| salida.sync_all())
        .map_err(|err| {
            ErrorActualizacion::Extraccion(format!(
                "no se pudo sincronizar '{}': {err}",
                destino.display()
            ))
        })?;

    Ok(())
}

/// Ejecuta `<binario> --version` y comprueba que coincida con la versión esperada del manifiesto.
pub fn verificar_binario_extraido(
    binario: &Path,
    version_esperada: &str,
) -> Result<(), ErrorActualizacion> {
    let salida = Command::new(binario)
        .arg("--version")
        .output()
        .map_err(|err| {
            ErrorActualizacion::VerificacionBinario(format!(
                "no se pudo ejecutar '{} --version': {err}",
                binario.display()
            ))
        })?;

    if !salida.status.success() {
        return Err(ErrorActualizacion::VerificacionBinario(format!(
            "'--version' devolvió código de salida {}",
            salida.status
        )));
    }

    let texto = String::from_utf8_lossy(&salida.stdout);
    let primera_linea = texto.lines().next().unwrap_or("").trim();
    let esperada = format!("gfp {}", version_esperada.trim_start_matches('v'));
    if primera_linea != esperada {
        return Err(ErrorActualizacion::VerificacionBinario(format!(
            "se esperaba '{esperada}' y el binario devolvió '{primera_linea}'"
        )));
    }

    Ok(())
}

/// Reemplaza `destino` de forma atómica. Si `nuevo_binario` ya está en el mismo sistema de archivos
/// (como ocurre con `carpeta_staging`), hace `rename` directo sin copiar dos veces; ante `EXDEV`
/// recurre a un archivo temporal en el directorio de `destino`.
pub fn reemplazar_binario_atomico(
    nuevo_binario: &Path,
    destino: &Path,
) -> Result<(), ErrorActualizacion> {
    let Some(padre) = destino.parent() else {
        return Err(ErrorActualizacion::SinPermisosEscritura(
            destino.to_path_buf(),
        ));
    };

    establecer_permisos(nuevo_binario, 0o755)?;

    match fs::rename(nuevo_binario, destino) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::CrossesDevices => {
            copiar_archivo_atomico(nuevo_binario, destino, 0o755).map_err(|copy_err| {
                ErrorActualizacion::SistemaArchivos(format!(
                    "no se pudo reemplazar '{}': {copy_err}",
                    destino.display()
                ))
            })
        }
        Err(err) => {
            // Si el directorio destino no permite renombrar directamente, intentamos copia atómica
            // solo si el origen está fuera del directorio; en caso contrario propagamos el error.
            let _ = padre;
            Err(ErrorActualizacion::SistemaArchivos(format!(
                "no se pudo reemplazar '{}': {err}",
                destino.display()
            )))
        }
    }
}

/// Actualiza icono SVG y entrada `.desktop` de forma atómica solo si ya existían previamente.
pub fn actualizar_recursos_escritorio(
    paquete: &PaqueteExtraido,
    destino_binario: &Path,
    rutas: &RutasEscritorio,
) -> bool {
    let mut actualizados = false;

    if let Some(icono_origen) = &paquete.icono_svg
        && rutas.icono_svg.exists()
    {
        match copiar_archivo_atomico(icono_origen, &rutas.icono_svg, 0o644) {
            Ok(()) => {
                actualizados = true;
            }
            Err(err) => {
                tracing::warn!(
                    ruta = %rutas.icono_svg.display(),
                    error = %err,
                    "No se pudo actualizar el icono de escritorio"
                );
            }
        }
    }

    if let Some(plantilla_origen) = &paquete.plantilla_desktop
        && rutas.entrada_desktop.exists()
    {
        match fs::read_to_string(plantilla_origen) {
            Ok(plantilla) => {
                let exec = formatear_exec_desktop(destino_binario);
                let contenido = plantilla.replace("@EXEC@", &exec);
                if let Err(err) =
                    escribir_bytes_atomico(&rutas.entrada_desktop, contenido.as_bytes(), 0o644)
                {
                    tracing::warn!(
                        ruta = %rutas.entrada_desktop.display(),
                        error = %err,
                        "No se pudo actualizar el archivo .desktop"
                    );
                } else {
                    actualizados = true;
                }
            }
            Err(err) => {
                tracing::warn!(
                    ruta = %plantilla_origen.display(),
                    error = %err,
                    "No se pudo leer la plantilla .desktop del paquete"
                );
            }
        }
    }

    actualizados
}

/// Formatea la ruta del ejecutable para el campo `Exec=` según la especificación Desktop Entry.
fn formatear_exec_desktop(ruta: &Path) -> String {
    let texto = ruta.to_string_lossy();
    let requiere_comillas = texto.chars().any(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | '\\' | '>' | '<' | '~' | '|' | '&' | ';' | '$' | '*' | '?' | '#'
                    | '(' | ')' | '`'
            )
    });
    if !requiere_comillas {
        return texto.into_owned();
    }

    let mut escapado = String::with_capacity(texto.len() + 2);
    escapado.push('"');
    for c in texto.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            escapado.push('\\');
        }
        escapado.push(c);
    }
    escapado.push('"');
    escapado
}

fn copiar_archivo_atomico(origen: &Path, destino: &Path, modo_unix: u32) -> io::Result<()> {
    let padre = destino.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("la ruta '{}' no tiene directorio padre", destino.display()),
        )
    })?;
    let mut entrada = File::open(origen)?;
    let (mut salida, tmp_ruta, mut guardia) = crear_archivo_temporal_en(padre, ".gfp.update")?;
    io::copy(&mut entrada, &mut salida)?;
    salida.flush()?;
    salida.sync_all()?;
    drop(salida);
    aplicar_modo_unix(&tmp_ruta, modo_unix)?;
    fs::rename(&tmp_ruta, destino)?;
    guardia.desarmar();
    Ok(())
}

fn escribir_bytes_atomico(destino: &Path, datos: &[u8], modo_unix: u32) -> io::Result<()> {
    let padre = destino.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("la ruta '{}' no tiene directorio padre", destino.display()),
        )
    })?;
    let (mut salida, tmp_ruta, mut guardia) = crear_archivo_temporal_en(padre, ".gfp.update")?;
    salida.write_all(datos)?;
    salida.flush()?;
    salida.sync_all()?;
    drop(salida);
    aplicar_modo_unix(&tmp_ruta, modo_unix)?;
    fs::rename(&tmp_ruta, destino)?;
    guardia.desarmar();
    Ok(())
}

fn es_ruta_relativa_segura(ruta: &Path) -> bool {
    !ruta.is_absolute()
        && ruta
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn establecer_permisos(ruta: &Path, modo_unix: u32) -> Result<(), ErrorActualizacion> {
    aplicar_modo_unix(ruta, modo_unix).map_err(|err| {
        ErrorActualizacion::SistemaArchivos(format!(
            "no se pudieron aplicar permisos en '{}': {err}",
            ruta.display()
        ))
    })
}

fn aplicar_modo_unix(ruta: &Path, modo_unix: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(ruta, fs::Permissions::from_mode(modo_unix))
    }
    #[cfg(not(unix))]
    {
        let _ = (ruta, modo_unix);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tar::Builder;
    use tempfile::tempdir;

    fn crear_tar_en_archivo(ruta: &Path, entradas: &[(&str, &[u8])]) {
        let encoder = GzEncoder::new(Vec::new(), Compression::default());
        let mut builder = Builder::new(encoder);
        for (nombre, contenido) in entradas {
            let mut header = tar::Header::new_gnu();
            header.set_size(contenido.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, *nombre, *contenido).unwrap();
        }
        let datos = builder.into_inner().unwrap().finish().unwrap();
        fs::write(ruta, datos).unwrap();
    }

    #[test]
    fn rechaza_binario_duplicado_y_entrada_que_supera_limite_descomprimido() {
        let tmp = tempdir().unwrap();
        let tar_dup = tmp.path().join("dup.tar.gz");
        crear_tar_en_archivo(
            &tar_dup,
            &[("gfp-x86_64/gfp", b"uno"), ("gfp", b"dos")],
        );
        let stage_dup = tmp.path().join("stage_dup");
        fs::create_dir(&stage_dup).unwrap();
        let err = extraer_paquete_tar_gz_con_limites(&tar_dup, &stage_dup, 1024, 1024)
            .err()
            .expect("debe rechazar binarios duplicados");
        assert!(matches!(err, ErrorActualizacion::Extraccion(_)));

        let tar_grande = tmp.path().join("grande.tar.gz");
        let relleno = vec![b'A'; 4096];
        crear_tar_en_archivo(&tar_grande, &[("gfp-x86_64/gfp", &relleno)]);
        let stage_grande = tmp.path().join("stage_grande");
        fs::create_dir(&stage_grande).unwrap();
        let err = extraer_paquete_tar_gz_con_limites(&tar_grande, &stage_grande, 1024, 1024)
            .err()
            .expect("debe rechazar archivo que excede el límite descomprimido");
        assert!(matches!(err, ErrorActualizacion::Extraccion(_)));
        assert!(!stage_grande.join("gfp").exists());
    }

    #[test]
    fn formatea_exec_desktop_con_y_sin_espacios_o_caracteres_especiales() {
        assert_eq!(
            formatear_exec_desktop(Path::new("/home/user/.local/bin/gfp")),
            "/home/user/.local/bin/gfp"
        );
        assert_eq!(
            formatear_exec_desktop(Path::new("/home/mi usuario/bin/gfp")),
            "\"/home/mi usuario/bin/gfp\""
        );
        assert_eq!(
            formatear_exec_desktop(Path::new("/tmp/a$b\"c/gfp")),
            "\"/tmp/a\\$b\\\"c/gfp\""
        );
    }
}
