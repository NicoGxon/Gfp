use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Configuracion, DirectorioApp, Preferencias};

static CONTADOR_TEMPORAL: AtomicU64 = AtomicU64::new(0);

impl Configuracion {
    /// Solo crea el archivo si no existe. Un archivo ilegible o inválido no se reemplaza.
    pub fn cargar(directorio: &DirectorioApp) -> Result<Self, String> {
        Self::cargar_con_estado(directorio).map(|(config, _)| config)
    }

    /// Igual que [`Self::cargar`], indicando además si `config.toml` fue creado por defecto.
    pub fn cargar_con_estado(directorio: &DirectorioApp) -> Result<(Self, bool), String> {
        match Self::leer(directorio)? {
            Some(config) => {
                tracing::debug!(
                    ruta = %directorio.archivo_config().display(),
                    "Configuración leída desde disco"
                );
                Ok((config, false))
            }
            None => {
                let config = Self::default();
                config.guardar(directorio)?;
                tracing::debug!(
                    ruta = %directorio.archivo_config().display(),
                    "Archivo config.toml creado con valores por defecto"
                );
                Ok((config, true))
            }
        }
    }

    fn leer(directorio: &DirectorioApp) -> Result<Option<Self>, String> {
        let ruta = directorio.archivo_config();
        let contenido = match fs::read_to_string(&ruta) {
            Ok(contenido) => contenido,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("No se pudo leer '{}': {e}", ruta.display())),
        };
        toml::from_str(&contenido)
            .map(Some)
            .map_err(|e| format!("No se pudo interpretar '{}': {e}", ruta.display()))
    }

    fn actualizar_en_disco(
        &mut self,
        directorio: &DirectorioApp,
        modificar: impl FnOnce(&mut Self),
    ) -> Result<(), String> {
        let mut nueva = Self::leer(directorio)?.unwrap_or_else(|| self.clone());
        modificar(&mut nueva);
        nueva.guardar(directorio)?;
        *self = nueva;
        Ok(())
    }

    /// Persiste las preferencias del usuario preservando el resto del TOML (como `base_datos_activa`).
    pub fn guardar_preferencias(
        &mut self,
        directorio: &DirectorioApp,
        preferencias: Preferencias,
    ) -> Result<(), String> {
        self.actualizar_en_disco(directorio, |nueva| {
            nueva.aplicar_preferencias(preferencias);
        })
    }

    /// Persiste únicamente `base_datos_activa` preservando el resto de secciones del TOML.
    pub fn guardar_base_datos_activa(
        &mut self,
        directorio: &DirectorioApp,
        base_datos_activa: Option<String>,
    ) -> Result<(), String> {
        self.actualizar_en_disco(directorio, |nueva| {
            nueva.base_datos_activa = base_datos_activa;
        })
    }

    /// Guarda la configuración en `config.toml` de forma legible.
    pub fn guardar(&self, directorio: &DirectorioApp) -> Result<(), String> {
        let ruta = directorio.archivo_config();
        let contenido = toml::to_string_pretty(self)
            .map_err(|e| format!("No se pudo serializar la configuración: {}", e))?;

        escribir_atomico(&ruta, &contenido)
            .map_err(|e| format!("No se pudo escribir '{}': {}", ruta.display(), e))?;
        tracing::debug!(ruta = %ruta.display(), "Configuración guardada en disco");
        Ok(())
    }
}

struct GuardiaTemporal {
    ruta: Option<PathBuf>,
}

impl GuardiaTemporal {
    fn nuevo(ruta: PathBuf) -> Self {
        Self { ruta: Some(ruta) }
    }

    fn desarmar(&mut self) {
        self.ruta = None;
    }
}

impl Drop for GuardiaTemporal {
    fn drop(&mut self) {
        if let Some(ruta) = &self.ruta {
            let _ = fs::remove_file(ruta);
        }
    }
}

fn escribir_atomico(ruta: &Path, contenido: &str) -> io::Result<()> {
    let padre = ruta.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("la ruta '{}' no tiene directorio padre", ruta.display()),
        )
    })?;
    let pid = std::process::id();
    let (mut archivo, tmp) = (0..100)
        .find_map(|_| {
            let seq = CONTADOR_TEMPORAL.fetch_add(1, Ordering::Relaxed);
            let candidato = padre.join(format!(".config.{pid}.{seq}.toml.tmp"));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidato)
            {
                Ok(archivo) => Some(Ok((archivo, candidato))),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => None,
                Err(err) => Some(Err(err)),
            }
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!(
                    "no se pudo reservar un archivo temporal único en '{}'",
                    padre.display()
                ),
            )
        })??;

    let mut guardia = GuardiaTemporal::nuevo(tmp.clone());
    archivo.write_all(contenido.as_bytes())?;
    archivo.flush()?;
    archivo.sync_all()?;
    drop(archivo);
    fs::rename(&tmp, ruta)?;
    guardia.desarmar();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ActualizacionesConfig, AparienciaConfig, DiasRetencion, EfectoFondo, EstiloBordes,
        FormatoFecha, FormatoNumero, NivelLog, OpacidadVentana, Preferencias, RegistroConfig,
        TamanoFuente, VistaInicial,
    };
    use tempfile::{TempDir, tempdir};

    fn dir_temporal() -> (TempDir, DirectorioApp) {
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        (tmp, dir)
    }

    #[test]
    fn cargar_crea_config_por_defecto_y_no_deja_archivo_temporal() {
        let (_tmp, dir) = dir_temporal();
        let (cfg, creada) = Configuracion::cargar_con_estado(&dir).unwrap();

        assert!(creada);
        assert_eq!(cfg, Configuracion::default());
        assert!(dir.archivo_config().is_file());
        let temporales: Vec<_> = fs::read_dir(dir.raiz())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(temporales.is_empty(), "quedaron temporales: {temporales:?}");

        let (recargada, creada_de_nuevo) = Configuracion::cargar_con_estado(&dir).unwrap();
        assert!(!creada_de_nuevo);
        assert_eq!(recargada, cfg);
    }

    #[test]
    fn guardar_y_recargar_preserva_todos_los_campos_y_vuelve_a_fuentes_del_sistema() {
        let (_tmp, dir) = dir_temporal();
        let mut cfg = Configuracion::default();
        cfg.apariencia.tema = "Gruvbox Dark".into();
        cfg.apariencia.fuente_ui = Some("Inter".into());
        cfg.apariencia.fuente_mono = Some("DejaVu Sans Mono".into());
        cfg.apariencia.tamano_fuente = TamanoFuente::nuevo(22);
        cfg.apariencia.estilo_bordes = EstiloBordes::Redondeado;
        cfg.apariencia.opacidad = OpacidadVentana::nuevo(75);
        cfg.apariencia.efecto_fondo = EfectoFondo::Desenfoque;
        cfg.apariencia.sidebar_colapsada_inicio = true;
        cfg.formato.formato_fecha = FormatoFecha::Latam;
        cfg.formato.formato_numero = FormatoNumero::ComaDecimal;
        cfg.formato.moneda_predeterminada = Some("COP".into());
        cfg.formato.vista_inicial = VistaInicial::Movimientos;
        cfg.registro.nivel = NivelLog::Debug;
        cfg.registro.archivo_habilitado = false;
        cfg.registro.dias_retencion = DiasRetencion::nuevo(30);
        cfg.actualizaciones.buscar_al_inicio = false;
        cfg.base_datos_activa = Some("negocio.db".into());

        cfg.guardar(&dir).unwrap();
        assert_eq!(Configuracion::cargar(&dir).unwrap(), cfg);

        // Volver a "Sistema" (None) debe persistir tras reiniciar
        cfg.apariencia.fuente_ui = None;
        cfg.apariencia.fuente_mono = None;
        cfg.guardar(&dir).unwrap();
        let recargada = Configuracion::cargar(&dir).unwrap();
        assert_eq!(recargada.apariencia.fuente_ui, None);
        assert_eq!(recargada.apariencia.fuente_mono, None);
    }

    #[test]
    fn un_toml_invalido_no_se_sobrescribe_ni_modifica_el_estado() {
        let (_tmp, dir) = dir_temporal();
        fs::write(dir.archivo_config(), "[apariencia").unwrap();

        assert!(Configuracion::cargar(&dir).is_err());
        let mut config = Configuracion::default();
        let cambio = Preferencias {
            apariencia: AparienciaConfig {
                tema: "Neon".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(config.guardar_preferencias(&dir, cambio).is_err());
        assert_eq!(config, Configuracion::default());
        assert_eq!(
            fs::read_to_string(dir.archivo_config()).unwrap(),
            "[apariencia"
        );
    }

    #[test]
    fn toml_sin_seccion_registro_usa_valores_por_defecto() {
        let (_tmp, dir) = dir_temporal();
        let toml_antiguo = r#"
base_datos_activa = "principal.db"

[apariencia]
tema = "Neon"

[formato]
formato_fecha = "latam"
"#;
        fs::write(dir.archivo_config(), toml_antiguo).unwrap();

        let cfg = Configuracion::cargar(&dir).unwrap();
        assert_eq!(cfg.apariencia.tema, "Neon");
        assert_eq!(cfg.apariencia.opacidad, OpacidadVentana::default());
        assert_eq!(cfg.apariencia.efecto_fondo, EfectoFondo::Ninguno);
        assert_eq!(cfg.formato.formato_fecha, FormatoFecha::Latam);
        assert_eq!(cfg.registro, RegistroConfig::default());
        assert_eq!(cfg.actualizaciones, ActualizacionesConfig::default());
        assert_eq!(cfg.base_datos_activa.as_deref(), Some("principal.db"));
    }

    #[test]
    fn guardar_preferencias_y_base_datos_activa_crean_archivo_y_preservan_otras_secciones() {
        let (_tmp, dir) = dir_temporal();

        // Guardar base_datos_activa cuando config.toml aún no existe crea el archivo
        let mut config = Configuracion::default();
        config
            .guardar_base_datos_activa(&dir, Some("personal.db".into()))
            .unwrap();
        assert!(dir.archivo_config().is_file());

        // Otra instancia en memoria actualiza preferencias sin perder base_datos_activa en disco
        let mut otra_sesion = Configuracion::default();
        let nueva_apariencia = AparienciaConfig {
            tema: "Neon".into(),
            ..Default::default()
        };
        let nuevo_formato = crate::FormatoConfig {
            formato_fecha: FormatoFecha::Latam,
            formato_numero: FormatoNumero::PuntoDecimal,
            moneda_predeterminada: Some("COP".into()),
            vista_inicial: VistaInicial::Cuentas,
        };
        let nuevo_registro = RegistroConfig {
            nivel: NivelLog::Warn,
            archivo_habilitado: false,
            dias_retencion: DiasRetencion::nuevo(7),
        };
        let nuevas_actualizaciones = ActualizacionesConfig {
            buscar_al_inicio: false,
        };
        let nuevas_preferencias = Preferencias {
            apariencia: nueva_apariencia.clone(),
            formato: nuevo_formato.clone(),
            registro: nuevo_registro.clone(),
            actualizaciones: nuevas_actualizaciones.clone(),
        };
        otra_sesion
            .guardar_preferencias(&dir, nuevas_preferencias)
            .unwrap();

        assert_eq!(otra_sesion.base_datos_activa.as_deref(), Some("personal.db"));
        assert_eq!(Configuracion::cargar(&dir).unwrap(), otra_sesion);

        // Ahora la primera instancia cambia base_datos_activa sin perder las preferencias en disco
        config
            .guardar_base_datos_activa(&dir, Some("negocio.db".into()))
            .unwrap();
        assert_eq!(config.apariencia, nueva_apariencia);
        assert_eq!(config.formato, nuevo_formato);
        assert_eq!(config.registro, nuevo_registro);
        assert_eq!(config.actualizaciones, nuevas_actualizaciones);
        assert_eq!(config.base_datos_activa.as_deref(), Some("negocio.db"));
        assert_eq!(Configuracion::cargar(&dir).unwrap(), config);
    }
}
