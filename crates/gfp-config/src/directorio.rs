use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::DiasRetencion;

const ENV_DATA_DIR: &str = "GFP_DATA_DIR";
const DIR_DEV: &str = ".gfp-dev";
const DIR_APP: &str = "gfp";
const SUBDIR_DATABASES: &str = "databases";
const SUBDIR_LOGS: &str = "logs";
const SUBDIR_THEMES: &str = "themes";
const ARCHIVO_CONFIG: &str = "config.toml";
const DB_POR_DEFECTO: &str = "principal.db";
const PREFIJO_ARCHIVO_LOG: &str = "gfp.log";
const SEGUNDOS_POR_DIA: u64 = 86_400;

/// Gestiona la estructura centralizada de archivos de la aplicación:
/// ```text
/// <raiz>/
/// ├── config.toml
/// ├── databases/
/// │   └── principal.db
/// ├── logs/
/// │   └── gfp.log.YYYY-MM-DD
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
        fs::create_dir_all(dir.carpeta_logs())?;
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

    pub fn carpeta_logs(&self) -> PathBuf {
        self.raiz.join(SUBDIR_LOGS)
    }

    pub fn prefijo_archivo_log() -> &'static str {
        PREFIJO_ARCHIVO_LOG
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

    /// Valida un nombre de base de datos y construye su ruta dentro de `databases/`.
    ///
    /// Rechaza nombres vacíos, ocultos, demasiado largos o con caracteres/rutas inválidas.
    pub fn validar_ruta_database(&self, nombre: &str) -> Result<PathBuf, String> {
        let limpio = nombre.trim();
        if limpio.is_empty() {
            return Err("Escribe un nombre para la base de datos.".into());
        }

        let base = if limpio
            .get(limpio.len().saturating_sub(3)..)
            .is_some_and(|sufijo| sufijo.eq_ignore_ascii_case(".db"))
        {
            &limpio[..limpio.len() - 3]
        } else {
            limpio
        };
        let base = base.trim();

        if base.is_empty() {
            return Err("El nombre de la base de datos no puede estar vacío.".into());
        }
        if base.chars().count() > 100 {
            return Err("El nombre no puede superar los 100 caracteres.".into());
        }
        if base.starts_with('.') || base.ends_with('.') {
            return Err("El nombre no puede empezar ni terminar con un punto.".into());
        }
        if base.contains("..")
            || base.chars().any(|c| {
                c.is_control()
                    || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            })
        {
            return Err(
                "El nombre contiene caracteres no permitidos (como /, \\, :, *, ?, \", <, >, |)."
                    .into(),
            );
        }

        Ok(self.carpeta_databases().join(format!("{base}.db")))
    }

    /// Compara dos rutas teniendo en cuenta enlaces simbólicos o rutas relativas.
    pub fn misma_ruta(a: &Path, b: &Path) -> bool {
        match (fs::canonicalize(a), fs::canonicalize(b)) {
            (Ok(ca), Ok(cb)) => ca == cb,
            _ => a == b,
        }
    }

    /// Indica si la ruta corresponde a un archivo `.db` gestionado dentro de `databases/`.
    pub fn es_database_gestionada(&self, ruta: &Path) -> bool {
        let ext_ok = ruta
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("db"))
            .unwrap_or(false);
        let padre_ok = ruta
            .parent()
            .map(|p| Self::misma_ruta(p, &self.carpeta_databases()))
            .unwrap_or(false);
        ext_ok && padre_ok
    }

    /// Devuelve el valor a guardar en `config.toml` para `base_datos_activa`.
    /// Si la base de datos está en `databases/`, guarda solo el nombre de archivo.
    pub fn nombre_database_para_config(&self, ruta: &Path) -> String {
        if self.es_database_gestionada(ruta)
            && let Some(nombre) = ruta.file_name().and_then(|n| n.to_str())
        {
            return nombre.to_owned();
        }
        ruta.to_string_lossy().into_owned()
    }

    /// Resuelve el valor guardado en `config.toml` solo si el archivo todavía existe en disco.
    pub fn resolver_base_datos_activa(&self, guardada: Option<&str>) -> Option<PathBuf> {
        let valor = guardada?.trim();
        if valor.is_empty() {
            return None;
        }
        let candidata = Path::new(valor);
        let ruta = if candidata.is_absolute() {
            candidata.to_path_buf()
        } else {
            let ruta = self.carpeta_databases().join(candidata);
            if !self.es_database_gestionada(&ruta) {
                return None;
            }
            ruta
        };
        ruta.is_file().then_some(ruta)
    }

    /// Sugiere un nombre disponible para un respaldo en `databases/` sin extensión `.db`.
    pub fn nombre_respaldo_sugerido(&self, origen: &Path, fecha: &str) -> String {
        let stem = origen
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("base");
        let base = format!("{stem}-respaldo-{fecha}");
        if !self.carpeta_databases().join(format!("{base}.db")).exists() {
            return base;
        }
        for n in 2..=999 {
            let candidato = format!("{base}-{n}");
            if !self
                .carpeta_databases()
                .join(format!("{candidato}.db"))
                .exists()
            {
                return candidato;
            }
        }
        base
    }

    /// Renombra una base de datos gestionada dentro de `databases/` (y sus archivos auxiliares SQLite).
    ///
    /// Verifica previamente que ni el archivo principal ni ningún auxiliar SQLite (`-wal`, `-shm`,
    /// `-journal`) colisionen en el destino, y revierte todos los movimientos si alguno falla.
    pub fn renombrar_database(&self, origen: &Path, nuevo_nombre: &str) -> Result<PathBuf, String> {
        if !self.es_database_gestionada(origen) {
            return Err(
                "Solo se pueden renombrar bases de datos ubicadas en la carpeta de GFP.".into(),
            );
        }
        if !origen.is_file() {
            return Err("La base de datos seleccionada ya no existe.".into());
        }
        let destino = self.validar_ruta_database(nuevo_nombre)?;
        if Self::misma_ruta(origen, &destino) {
            return Err("El nuevo nombre es igual al actual.".into());
        }
        Self::mover_archivos_database(origen, &destino)?;
        Ok(destino)
    }

    /// Mueve atómicamente (con rollback en caso de error) una base de datos y sus auxiliares SQLite.
    pub fn mover_archivos_database(origen: &Path, destino: &Path) -> Result<(), String> {
        const SUFIJOS: [&str; 3] = ["-wal", "-shm", "-journal"];

        if ruta_existe(destino) {
            let nombre = destino.file_name().unwrap_or_default().to_string_lossy();
            return Err(format!("Ya existe una base de datos llamada '{nombre}'."));
        }
        for sufijo in SUFIJOS {
            let aux_destino = ruta_auxiliar_sqlite(destino, sufijo);
            if ruta_existe(&aux_destino) {
                let nombre = aux_destino
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                return Err(format!(
                    "No se puede renombrar porque ya existe el archivo auxiliar '{nombre}' en el destino."
                ));
            }
        }

        let mut plan = vec![(origen.to_path_buf(), destino.to_path_buf())];
        for sufijo in SUFIJOS {
            let aux_origen = ruta_auxiliar_sqlite(origen, sufijo);
            if ruta_existe(&aux_origen) {
                plan.push((aux_origen, ruta_auxiliar_sqlite(destino, sufijo)));
            }
        }

        let mut movidos: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(plan.len());
        for (src, dst) in plan {
            if let Err(err) = fs::rename(&src, &dst) {
                tracing::debug!(
                    origen = %src.display(),
                    destino = %dst.display(),
                    error = %err,
                    "Error al mover archivo de base de datos; revirtiendo cambios"
                );
                for (orig, dest) in movidos.into_iter().rev() {
                    if let Err(rb_err) = fs::rename(&dest, &orig) {
                        tracing::error!(
                            origen = %dest.display(),
                            destino = %orig.display(),
                            error = %rb_err,
                            "No se pudo revertir el movimiento de archivo auxiliar"
                        );
                    }
                }
                return Err(format!(
                    "No se pudo renombrar '{}': {err}",
                    src.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
            movidos.push((src, dst));
        }

        tracing::debug!(
            origen = %origen.display(),
            destino = %destino.display(),
            archivos = movidos.len(),
            "Archivos de base de datos movidos"
        );
        Ok(())
    }

    /// Elimina una base de datos gestionada dentro de `databases/` junto con archivos auxiliares SQLite.
    pub fn eliminar_database(&self, ruta: &Path) -> Result<(), String> {
        if !self.es_database_gestionada(ruta) {
            return Err(
                "Solo se pueden eliminar bases de datos ubicadas en la carpeta de GFP.".into(),
            );
        }
        fs::remove_file(ruta).map_err(|err| {
            format!(
                "No se pudo eliminar '{}': {err}",
                ruta.file_name().unwrap_or_default().to_string_lossy()
            )
        })?;
        for sufijo in ["-wal", "-shm", "-journal"] {
            let aux = ruta_auxiliar_sqlite(ruta, sufijo);
            if let Err(err) = fs::remove_file(&aux)
                && err.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(
                    ruta = %aux.display(),
                    error = %err,
                    "No se pudo eliminar archivo auxiliar SQLite"
                );
            }
        }
        tracing::debug!(ruta = %ruta.display(), "Base de datos eliminada del disco");
        Ok(())
    }

    /// Lista los archivos `.db` existentes dentro de `databases/` ordenados alfabéticamente.
    pub fn listar_databases(&self) -> io::Result<Vec<PathBuf>> {
        listar_por_extensiones(&self.carpeta_databases(), &["db"])
    }

    /// Lista los archivos `.json` de temas añadidos por el usuario en `themes/`.
    pub fn listar_temas_usuario(&self) -> io::Result<Vec<PathBuf>> {
        listar_por_extensiones(&self.carpeta_themes(), &["json"])
    }

    /// Lista los archivos de registro generados por GFP en `logs/`, ordenados alfabéticamente.
    pub fn listar_logs(&self) -> io::Result<Vec<PathBuf>> {
        let mut archivos = Vec::new();
        for entrada in fs::read_dir(self.carpeta_logs())? {
            let ruta = entrada?.path();
            if ruta.is_file()
                && ruta
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(es_archivo_log)
            {
                archivos.push(ruta);
            }
        }
        archivos.sort();
        Ok(archivos)
    }

    /// Elimina archivos de registro en `logs/` cuya antigüedad supera `retencion` días.
    ///
    /// Devuelve el número de archivos eliminados. Solo afecta archivos con prefijo `gfp.log`.
    pub fn limpiar_logs_antiguos(&self, retencion: DiasRetencion) -> io::Result<usize> {
        self.limpiar_logs_antiguos_en(retencion, SystemTime::now())
    }

    fn limpiar_logs_antiguos_en(
        &self,
        retencion: DiasRetencion,
        ahora: SystemTime,
    ) -> io::Result<usize> {
        let limite = Duration::from_secs(u64::from(retencion.valor()) * SEGUNDOS_POR_DIA);
        let mut eliminados = 0usize;

        for ruta in self.listar_logs()? {
            let Ok(metadata) = fs::metadata(&ruta) else {
                continue;
            };
            let Ok(modificado) = metadata.modified() else {
                continue;
            };
            let Ok(antiguedad) = ahora.duration_since(modificado) else {
                continue;
            };
            if antiguedad > limite {
                match fs::remove_file(&ruta) {
                    Ok(()) => eliminados += 1,
                    Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                    Err(err) => return Err(err),
                }
            }
        }

        Ok(eliminados)
    }
}

fn es_archivo_log(nombre: &str) -> bool {
    nombre == PREFIJO_ARCHIVO_LOG
        || nombre
            .strip_prefix(PREFIJO_ARCHIVO_LOG)
            .is_some_and(|resto| resto.starts_with('.'))
}

fn ruta_existe(ruta: &Path) -> bool {
    fs::symlink_metadata(ruta).is_ok()
}

fn ruta_auxiliar_sqlite(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut os = ruta.as_os_str().to_os_string();
    os.push(sufijo);
    PathBuf::from(os)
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
    use tempfile::{TempDir, tempdir};

    fn dir_temporal() -> (TempDir, DirectorioApp) {
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        (tmp, dir)
    }

    #[test]
    fn crea_estructura_de_carpetas_rutas_y_listas_ordenadas() {
        let (tmp, dir) = dir_temporal();
        let base = tmp.path();

        assert!(dir.raiz().is_dir());
        assert!(dir.carpeta_databases().is_dir());
        assert!(dir.carpeta_logs().is_dir());
        assert!(dir.carpeta_themes().is_dir());
        assert_eq!(dir.archivo_config(), base.join("config.toml"));
        assert_eq!(dir.db_por_defecto(), base.join("databases").join("principal.db"));
        assert_eq!(dir.ruta_database("negocio"), base.join("databases").join("negocio.db"));
        assert_eq!(
            dir.ruta_database("personal.db"),
            base.join("databases").join("personal.db")
        );

        // Bases de datos filtradas y ordenadas
        fs::write(dir.carpeta_databases().join("zeta.db"), b"").unwrap();
        fs::write(dir.carpeta_databases().join("alpha.DB"), b"").unwrap();
        fs::write(dir.carpeta_databases().join("notas.txt"), b"").unwrap();
        let nombres_db: Vec<_> = dir
            .listar_databases()
            .unwrap()
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
            .map(str::to_owned)
            .collect();
        assert_eq!(nombres_db, ["alpha.DB", "zeta.db"]);

        // Temas de usuario filtrados por .json y ordenados
        fs::write(dir.carpeta_themes().join("propio.JSON"), b"{}").unwrap();
        fs::write(dir.carpeta_themes().join("azul.json"), b"{}").unwrap();
        fs::write(dir.carpeta_themes().join("readme.md"), b"").unwrap();
        let nombres_temas: Vec<_> = dir
            .listar_temas_usuario()
            .unwrap()
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
            .map(str::to_owned)
            .collect();
        assert_eq!(nombres_temas, ["azul.json", "propio.JSON"]);
    }

    #[test]
    fn validar_ruta_database_acepta_unicode_y_rechaza_nombres_invalidos() {
        let (_tmp, dir) = dir_temporal();

        for nombre in ["negocio", "Años", "💰", "東京", "Café"] {
            let esperada = dir.carpeta_databases().join(format!("{nombre}.db"));
            assert_eq!(dir.validar_ruta_database(nombre).unwrap(), esperada);
            assert_eq!(
                dir.validar_ruta_database(&format!("  {nombre}.DB  ")).unwrap(),
                esperada
            );
        }

        // Límite de 100 caracteres (no bytes)
        let limite = "ñ".repeat(100);
        assert!(dir.validar_ruta_database(&format!("{limite}.db")).is_ok());
        assert!(dir.validar_ruta_database(&format!("{limite}ñ.db")).is_err());

        for invalido in [
            "",
            "   ",
            ".db",
            ".oculta",
            "termina.",
            "a..b",
            "../escape",
            "sub/dir",
            "mal:nombre",
            "salto\nlinea",
        ] {
            assert!(
                dir.validar_ruta_database(invalido).is_err(),
                "'{invalido}' debe rechazarse"
            );
        }
    }

    #[test]
    fn gestion_config_y_resolucion_de_base_datos_activa() {
        let (tmp, dir) = dir_temporal();
        let gestionada = dir.carpeta_databases().join("negocio.db");
        let externa = tmp.path().join("externa.db");
        let no_db = dir.carpeta_databases().join("notas.txt");
        fs::write(&gestionada, b"").unwrap();
        fs::write(&externa, b"").unwrap();
        fs::write(&no_db, b"").unwrap();

        assert!(dir.es_database_gestionada(&gestionada));
        assert!(dir.es_database_gestionada(&dir.carpeta_databases().join("MAYUS.DB")));
        assert!(!dir.es_database_gestionada(&no_db));
        assert!(!dir.es_database_gestionada(&externa));

        assert_eq!(dir.nombre_database_para_config(&gestionada), "negocio.db");
        assert_eq!(
            dir.nombre_database_para_config(&externa),
            externa.to_string_lossy()
        );

        assert_eq!(
            dir.resolver_base_datos_activa(Some("negocio.db")),
            Some(gestionada)
        );
        assert_eq!(
            dir.resolver_base_datos_activa(Some(&externa.to_string_lossy())),
            Some(externa)
        );
        assert_eq!(dir.resolver_base_datos_activa(Some("borrada.db")), None);
        assert_eq!(
            dir.resolver_base_datos_activa(Some(&tmp.path().join("no_existe.db").to_string_lossy())),
            None
        );
        assert_eq!(dir.resolver_base_datos_activa(Some("../fuera.db")), None);
        assert_eq!(dir.resolver_base_datos_activa(Some("   ")), None);
        assert_eq!(dir.resolver_base_datos_activa(None), None);
    }

    #[test]
    fn renombrar_y_eliminar_database_maneja_auxiliares_colisiones_y_errores() {
        let (tmp, dir) = dir_temporal();
        let carpeta = dir.carpeta_databases();
        let original = carpeta.join("vieja.db");
        fs::write(&original, b"db").unwrap();
        fs::write(ruta_auxiliar_sqlite(&original, "-wal"), b"wal").unwrap();
        fs::write(ruta_auxiliar_sqlite(&original, "-shm"), b"shm").unwrap();

        // No sobrescribe un auxiliar preexistente en el destino
        fs::write(carpeta.join("colision.db-wal"), b"ajeno").unwrap();
        assert!(dir.renombrar_database(&original, "colision").is_err());
        assert_eq!(fs::read(carpeta.join("colision.db-wal")).unwrap(), b"ajeno");
        assert!(original.is_file());
        assert!(!carpeta.join("colision.db").exists());

        // Renombrado válido mueve principal y auxiliares
        let renombrada = dir.renombrar_database(&original, "nueva").unwrap();
        assert_eq!(renombrada, carpeta.join("nueva.db"));
        assert!(!original.exists());
        assert!(renombrada.is_file());
        assert!(ruta_auxiliar_sqlite(&renombrada, "-wal").is_file());
        assert!(ruta_auxiliar_sqlite(&renombrada, "-shm").is_file());

        // Rechaza mismo nombre, destino existente, origen inexistente u origen externo
        assert!(dir.renombrar_database(&renombrada, "nueva").is_err());
        let otra = carpeta.join("otra.db");
        fs::write(&otra, b"db2").unwrap();
        assert!(dir.renombrar_database(&renombrada, "otra").is_err());
        assert!(dir.renombrar_database(&carpeta.join("fantasma.db"), "x").is_err());

        let externa = tmp.path().join("externa.db");
        fs::write(&externa, b"ext").unwrap();
        assert!(dir.renombrar_database(&externa, "movida").is_err());
        assert!(dir.eliminar_database(&externa).is_err());
        assert!(externa.exists());

        // Eliminar borra principal y auxiliares
        dir.eliminar_database(&renombrada).unwrap();
        assert!(!renombrada.exists());
        assert!(!ruta_auxiliar_sqlite(&renombrada, "-wal").exists());
        assert!(!ruta_auxiliar_sqlite(&renombrada, "-shm").exists());
    }

    #[test]
    fn nombre_respaldo_sugerido_incrementa_si_ya_existe() {
        let (_tmp, dir) = dir_temporal();
        let origen = dir.carpeta_databases().join("principal.db");
        fs::write(&origen, b"").unwrap();

        assert_eq!(
            dir.nombre_respaldo_sugerido(&origen, "2026-12-14"),
            "principal-respaldo-2026-12-14"
        );
        fs::write(
            dir.carpeta_databases()
                .join("principal-respaldo-2026-12-14.db"),
            b"",
        )
        .unwrap();
        assert_eq!(
            dir.nombre_respaldo_sugerido(&origen, "2026-12-14"),
            "principal-respaldo-2026-12-14-2"
        );
    }

    #[test]
    fn listar_y_limpiar_logs_filtra_por_prefijo_y_antiguedad() {
        let (_tmp, dir) = dir_temporal();

        let log_viejo = dir.carpeta_logs().join("gfp.log.2026-12-01");
        let log_reciente = dir.carpeta_logs().join("gfp.log.2026-12-18");
        let archivo_ajeno = dir.carpeta_logs().join("notas.txt");
        let prefijo_similar = dir.carpeta_logs().join("gfp.log_extra");

        fs::write(&log_viejo, b"viejo").unwrap();
        fs::write(&log_reciente, b"reciente").unwrap();
        fs::write(&archivo_ajeno, b"no tocar").unwrap();
        fs::write(&prefijo_similar, b"no tocar").unwrap();

        let nombres: Vec<_> = dir
            .listar_logs()
            .unwrap()
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
            .map(str::to_owned)
            .collect();
        assert_eq!(nombres, ["gfp.log.2026-12-01", "gfp.log.2026-12-18"]);

        // Dentro de la ventana de retención no se elimina nada
        let ahora_dentro = SystemTime::now() + Duration::from_secs(5 * SEGUNDOS_POR_DIA);
        assert_eq!(
            dir.limpiar_logs_antiguos_en(DiasRetencion::nuevo(14), ahora_dentro)
                .unwrap(),
            0
        );
        assert!(log_viejo.is_file());
        assert!(log_reciente.is_file());

        // Superada la retención se eliminan solo los archivos de log de GFP
        let ahora_vencido = SystemTime::now() + Duration::from_secs(15 * SEGUNDOS_POR_DIA);
        assert_eq!(
            dir.limpiar_logs_antiguos_en(DiasRetencion::nuevo(14), ahora_vencido)
                .unwrap(),
            2
        );
        assert!(!log_viejo.exists());
        assert!(!log_reciente.exists());
        assert!(archivo_ajeno.is_file());
        assert!(prefijo_similar.is_file());
    }
}
