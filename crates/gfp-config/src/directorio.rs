use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ENV_DATA_DIR: &str = "GFP_DATA_DIR";
const DIR_DEV: &str = ".gfp-dev";
const DIR_APP: &str = "gfp";
const SUBDIR_DATABASES: &str = "databases";
const SUBDIR_FONTS: &str = "fonts";
const SUBDIR_THEMES: &str = "themes";
const ARCHIVO_CONFIG: &str = "config.toml";
const DB_POR_DEFECTO: &str = "principal.db";

/// Gestiona la estructura centralizada de archivos de la aplicación:
/// ```text
/// <raiz>/
/// ├── config.toml
/// ├── databases/
/// │   └── principal.db
/// ├── fonts/
/// └── themes/
/// ```
///
/// Resolución de `<raiz>`:
/// 1. Variable de entorno `GFP_DATA_DIR` (si está definida y no vacía).
/// 2. En desarrollo (`cfg!(debug_assertions)`): `./.gfp-dev`.
/// 3. En producción (`!cfg!(debug_assertions)`): `$XDG_DATA_HOME/gfp` o `~/.local/share/gfp`.
#[derive(Debug, Clone)]
pub struct DirectorioApp {
    raiz: PathBuf,
}

impl DirectorioApp {
    /// Resuelve el directorio raíz según el entorno y crea las carpetas necesarias.
    pub fn inicializar() -> io::Result<Self> {
        let raiz = resolver_directorio_raiz();
        Self::desde_raiz(raiz)
    }

    /// Crea la estructura de carpetas a partir de una raíz explícita.
    pub fn desde_raiz(raiz: PathBuf) -> io::Result<Self> {
        let dir = Self { raiz };
        fs::create_dir_all(&dir.raiz)?;
        fs::create_dir_all(dir.carpeta_databases())?;
        fs::create_dir_all(dir.carpeta_fonts())?;
        fs::create_dir_all(dir.carpeta_themes())?;
        Ok(dir)
    }

    pub fn es_desarrollo() -> bool {
        cfg!(debug_assertions)
    }

    pub fn raiz(&self) -> &Path {
        &self.raiz
    }

    pub fn archivo_config(&self) -> PathBuf {
        self.raiz.join(ARCHIVO_CONFIG)
    }

    pub fn carpeta_databases(&self) -> PathBuf {
        self.raiz.join(SUBDIR_DATABASES)
    }

    pub fn carpeta_fonts(&self) -> PathBuf {
        self.raiz.join(SUBDIR_FONTS)
    }

    pub fn carpeta_themes(&self) -> PathBuf {
        self.raiz.join(SUBDIR_THEMES)
    }

    pub fn db_por_defecto(&self) -> PathBuf {
        self.carpeta_databases().join(DB_POR_DEFECTO)
    }

    /// Construye la ruta de una base de datos dentro de `databases/`, asegurando extensión `.db`.
    pub fn ruta_database(&self, nombre: &str) -> PathBuf {
        let limpio = nombre.trim();
        let archivo = if limpio.ends_with(".db") {
            limpio.to_string()
        } else {
            format!("{limpio}.db")
        };
        self.carpeta_databases().join(archivo)
    }

    /// Lista los archivos `.db` existentes dentro de `databases/` ordenados alfabéticamente.
    pub fn listar_databases(&self) -> io::Result<Vec<PathBuf>> {
        listar_por_extensiones(&self.carpeta_databases(), &["db"])
    }

    /// Lista los archivos `.ttf` y `.otf` añadidos por el usuario en `fonts/`.
    pub fn listar_fuentes_usuario(&self) -> io::Result<Vec<PathBuf>> {
        listar_por_extensiones(&self.carpeta_fonts(), &["ttf", "otf"])
    }

    /// Lista los archivos `.json` de temas añadidos por el usuario en `themes/`.
    pub fn listar_temas_usuario(&self) -> io::Result<Vec<PathBuf>> {
        listar_por_extensiones(&self.carpeta_themes(), &["json"])
    }
}

fn listar_por_extensiones(carpeta: &Path, extensiones: &[&str]) -> io::Result<Vec<PathBuf>> {
    let mut archivos = Vec::new();
    for entrada in fs::read_dir(carpeta)? {
        let ruta = entrada?.path();
        if ruta.is_file() {
            let ext_ok = ruta
                .extension()
                .and_then(|e| e.to_str())
                .map(|ext| extensiones.iter().any(|e| ext.eq_ignore_ascii_case(e)))
                .unwrap_or(false);
            if ext_ok {
                archivos.push(ruta);
            }
        }
    }
    archivos.sort();
    Ok(archivos)
}

fn resolver_directorio_raiz() -> PathBuf {
    if let Ok(personalizado) = env::var(ENV_DATA_DIR) {
        let limpio = personalizado.trim();
        if !limpio.is_empty() {
            return PathBuf::from(limpio);
        }
    }

    if cfg!(debug_assertions) {
        return PathBuf::from(DIR_DEV);
    }

    resolver_directorio_produccion()
}

fn resolver_directorio_produccion() -> PathBuf {
    if let Ok(xdg_data) = env::var("XDG_DATA_HOME") {
        let limpio = xdg_data.trim();
        if !limpio.is_empty() {
            return PathBuf::from(limpio).join(DIR_APP);
        }
    }

    if let Ok(home) = env::var("HOME") {
        let limpio = home.trim();
        if !limpio.is_empty() {
            return PathBuf::from(limpio)
                .join(".local")
                .join("share")
                .join(DIR_APP);
        }
    }

    PathBuf::from("gfp-data")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let mut ruta = env::temp_dir();
        let pid = std::process::id();
        ruta.push(format!("gfp_config_test_{nombre}_{pid}"));
        let _ = fs::remove_dir_all(&ruta);
        ruta
    }

    #[test]
    fn crea_estructura_de_carpetas_y_rutas_esperadas() {
        let base = carpeta_temporal("estructura");
        let dir = DirectorioApp::desde_raiz(base.clone()).expect("Debe crear estructura");

        assert!(dir.raiz().is_dir());
        assert!(dir.carpeta_databases().is_dir());
        assert!(dir.carpeta_fonts().is_dir());
        assert!(dir.carpeta_themes().is_dir());
        assert_eq!(dir.archivo_config(), base.join("config.toml"));
        assert_eq!(
            dir.db_por_defecto(),
            base.join("databases").join("principal.db")
        );
        assert_eq!(
            dir.ruta_database("negocio"),
            base.join("databases").join("negocio.db")
        );
        assert_eq!(
            dir.ruta_database("personal.db"),
            base.join("databases").join("personal.db")
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn listar_databases_filtra_solo_archivos_db_ordenados() {
        let base = carpeta_temporal("listar_dbs");
        let dir = DirectorioApp::desde_raiz(base.clone()).expect("Debe crear estructura");

        fs::write(dir.carpeta_databases().join("zeta.db"), b"").unwrap();
        fs::write(dir.carpeta_databases().join("alpha.db"), b"").unwrap();
        fs::write(dir.carpeta_databases().join("notas.txt"), b"").unwrap();

        let lista = dir.listar_databases().expect("Debe listar databases");
        let nombres: Vec<_> = lista
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
            .collect();

        assert_eq!(nombres, vec!["alpha.db", "zeta.db"]);

        let _ = fs::remove_dir_all(&base);
    }
}
