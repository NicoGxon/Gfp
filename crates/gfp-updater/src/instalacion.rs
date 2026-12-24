use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use flate2::read::GzDecoder;
use tar::Archive;

use crate::error::ErrorActualizacion;
use crate::red::copiar_con_limpieza;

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

/// Crea un directorio temporal dentro de `padre` (mismo filesystem) con limpieza automática al salir.
pub fn crear_staging_en(padre: &Path) -> Result<(PathBuf, GuardiaDirectorioTemporal), ErrorActualizacion> {
    let pid = std::process::id();
    for intento in 0..100u32 {
        let nombre = format!(".gfp-update-stage-{pid}-{intento}");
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

    let prueba = padre.join(format!(".gfp.perm.{}.tmp", std::process::id()));
    match File::create(&prueba) {
        Ok(_) => {
            let _ = fs::remove_file(&prueba);
            Ok(canonica)
        }
        Err(_) => Err(ErrorActualizacion::SinPermisosEscritura(canonica)),
    }
}

/// Extrae el binario `gfp` y los recursos de escritorio desde un `.tar.gz` oficial.
pub fn extraer_paquete_tar_gz(
    tarball: &Path,
    carpeta_destino: &Path,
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

        let destino_extraccion = match componentes.as_slice() {
            ["gfp"] | [_, "gfp"] => {
                let dst = carpeta_destino.join("gfp");
                binario = Some(dst.clone());
                Some(dst)
            }
            ["assets", "desktop", "gfp.svg"] | [_, "assets", "desktop", "gfp.svg"] => {
                let dst = carpeta_destino.join("gfp.svg");
                icono_svg = Some(dst.clone());
                Some(dst)
            }
            ["assets", "desktop", "gfp.desktop.in"] | [_, "assets", "desktop", "gfp.desktop.in"] => {
                let dst = carpeta_destino.join("gfp.desktop.in");
                plantilla_desktop = Some(dst.clone());
                Some(dst)
            }
            _ => None,
        };

        if let Some(dst) = destino_extraccion {
            let mut salida = File::create(&dst).map_err(|err| {
                ErrorActualizacion::Extraccion(format!(
                    "no se pudo crear '{}': {err}",
                    dst.display()
                ))
            })?;
            io::copy(&mut entrada, &mut salida).map_err(|err| {
                ErrorActualizacion::Extraccion(format!(
                    "error extrayendo '{}': {err}",
                    ruta_rel.display()
                ))
            })?;
        }
    }

    let binario = binario.ok_or_else(|| {
        ErrorActualizacion::Extraccion("el paquete no contiene el binario 'gfp'".into())
    })?;

    establecer_permisos_ejecutable(&binario)?;

    Ok(PaqueteExtraido {
        binario,
        icono_svg,
        plantilla_desktop,
    })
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

/// Reemplaza `destino` de forma atómica usando un archivo temporal en el mismo directorio.
pub fn reemplazar_binario_atomico(
    nuevo_binario: &Path,
    destino: &Path,
) -> Result<(), ErrorActualizacion> {
    let Some(padre) = destino.parent() else {
        return Err(ErrorActualizacion::SinPermisosEscritura(
            destino.to_path_buf(),
        ));
    };

    let tmp = padre.join(format!(".gfp.update.{}.tmp", std::process::id()));
    let mut guardia = GuardiaArchivoTemporal::nuevo(tmp.clone());

    copiar_con_limpieza(nuevo_binario, &tmp).map_err(|err| {
        ErrorActualizacion::SistemaArchivos(format!(
            "no se pudo preparar el binario temporal '{}': {err}",
            tmp.display()
        ))
    })?;
    establecer_permisos_ejecutable(&tmp)?;

    fs::rename(&tmp, destino).map_err(|err| {
        ErrorActualizacion::SistemaArchivos(format!(
            "no se pudo reemplazar '{}': {err}",
            destino.display()
        ))
    })?;

    guardia.desarmar();
    Ok(())
}

/// Actualiza icono SVG y entrada `.desktop` solo si el usuario ya tenía integración de escritorio.
pub fn actualizar_recursos_escritorio(
    paquete: &PaqueteExtraido,
    destino_binario: &Path,
    rutas: &RutasEscritorio,
) -> bool {
    let mut actualizados = false;

    if let Some(icono_origen) = &paquete.icono_svg
        && rutas.icono_svg.exists()
    {
        match copiar_con_limpieza(icono_origen, &rutas.icono_svg) {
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
                let contenido = plantilla.replace("@EXEC@", &destino_binario.to_string_lossy());
                if let Err(err) = fs::write(&rutas.entrada_desktop, contenido) {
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

fn es_ruta_relativa_segura(ruta: &Path) -> bool {
    !ruta.is_absolute()
        && ruta
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn establecer_permisos_ejecutable(ruta: &Path) -> Result<(), ErrorActualizacion> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(ruta, fs::Permissions::from_mode(0o755)).map_err(|err| {
            ErrorActualizacion::SistemaArchivos(format!(
                "no se pudieron aplicar permisos de ejecución en '{}': {err}",
                ruta.display()
            ))
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = ruta;
    }
    Ok(())
}
