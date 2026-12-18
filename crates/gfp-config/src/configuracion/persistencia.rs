use std::{fs, io};

use crate::{AparienciaConfig, Configuracion, DirectorioApp};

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

    /// Persiste apariencia, formato y registro preservando el resto de secciones del TOML.
    pub fn guardar_preferencias(
        &mut self,
        directorio: &DirectorioApp,
        apariencia: AparienciaConfig,
        formato: crate::FormatoConfig,
        registro: crate::RegistroConfig,
    ) -> Result<(), String> {
        self.actualizar_en_disco(directorio, |nueva| {
            nueva.apariencia = apariencia;
            nueva.formato = formato;
            nueva.registro = registro;
        })
    }

    /// Revalida el archivo antes de guardar: la aplicación puede haberse
    /// iniciado con valores de respaldo o el usuario haber editado el TOML.
    pub fn guardar_interfaz(
        &mut self,
        directorio: &DirectorioApp,
        apariencia: AparienciaConfig,
        formato: crate::FormatoConfig,
    ) -> Result<(), String> {
        self.actualizar_en_disco(directorio, |nueva| {
            nueva.apariencia = apariencia;
            nueva.formato = formato;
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

fn escribir_atomico(ruta: &std::path::Path, contenido: &str) -> io::Result<()> {
    let tmp = ruta.with_extension("toml.tmp");
    fs::write(&tmp, contenido)?;
    fs::rename(&tmp, ruta)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DiasRetencion, EstiloBordes, FormatoFecha, FormatoNumero, NivelLog, RegistroConfig,
        TamanoFuente, VistaInicial,
    };
    use std::env;

    fn dir_temporal(nombre: &str) -> DirectorioApp {
        let mut ruta = env::temp_dir();
        ruta.push(format!("gfp_cfg_test_{nombre}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&ruta);
        DirectorioApp::desde_raiz(ruta).expect("Debe crear directorio temporal")
    }

    #[test]
    fn cargar_crea_config_por_defecto_si_no_existe() {
        let dir = dir_temporal("defecto");
        let (cfg, creada) =
            Configuracion::cargar_con_estado(&dir).expect("Debe cargar configuración por defecto");

        assert!(creada);
        assert_eq!(cfg, Configuracion::default());
        assert!(dir.archivo_config().is_file());

        let (recargada, creada_de_nuevo) =
            Configuracion::cargar_con_estado(&dir).expect("Debe leer configuración existente");
        assert!(!creada_de_nuevo);
        assert_eq!(recargada, cfg);

        let _ = fs::remove_dir_all(dir.raiz());
    }

    #[test]
    fn guardar_y_recargar_preserva_todos_los_campos() {
        let dir = dir_temporal("roundtrip");
        let mut cfg = Configuracion::default();
        cfg.apariencia.tema = "Gruvbox Dark".to_string();
        cfg.apariencia.fuente_ui = Some("Minipax".to_string());
        cfg.apariencia.fuente_mono = Some("Katagami Mono".to_string());
        cfg.apariencia.tamano_fuente = TamanoFuente::nuevo(22);
        cfg.apariencia.estilo_bordes = EstiloBordes::Redondeado;
        cfg.apariencia.sidebar_colapsada_inicio = true;
        cfg.formato.formato_fecha = FormatoFecha::Latam;
        cfg.formato.formato_numero = FormatoNumero::ComaDecimal;
        cfg.formato.moneda_predeterminada = Some("COP".to_string());
        cfg.formato.vista_inicial = VistaInicial::Movimientos;
        cfg.registro.nivel = NivelLog::Debug;
        cfg.registro.archivo_habilitado = false;
        cfg.registro.dias_retencion = DiasRetencion::nuevo(30);
        cfg.base_datos_activa = Some("negocio.db".to_string());

        cfg.guardar(&dir).expect("Debe guardar config.toml");
        let recargada = Configuracion::cargar(&dir).expect("Debe recargar config.toml");

        assert_eq!(recargada, cfg);

        let _ = fs::remove_dir_all(dir.raiz());
    }

    #[test]
    fn elegir_sistema_sobrevive_al_reinicio() {
        let dir = dir_temporal("sistema");
        let mut config = Configuracion::default();
        config.apariencia.fuente_ui = None;
        config.apariencia.fuente_mono = None;
        config.guardar(&dir).unwrap();
        assert_eq!(Configuracion::cargar(&dir).unwrap(), config);
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn un_toml_invalido_no_se_sobrescribe_ni_modifica_el_estado() {
        let dir = dir_temporal("invalido");
        fs::write(dir.archivo_config(), "[apariencia").unwrap();
        assert!(Configuracion::cargar(&dir).is_err());
        let mut config = Configuracion::default();
        let cambio = AparienciaConfig {
            tema: "Neon".into(),
            ..Default::default()
        };
        assert!(
            config
                .guardar_interfaz(&dir, cambio, Default::default())
                .is_err()
        );
        assert_eq!(config, Configuracion::default());
        assert_eq!(
            fs::read_to_string(dir.archivo_config()).unwrap(),
            "[apariencia"
        );
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn guardar_interfaz_respeta_las_otras_secciones_del_disco() {
        let dir = dir_temporal("solo_apariencia");
        let mut config = Configuracion::cargar(&dir).unwrap();
        let mut editada = config.clone();
        editada.base_datos_activa = Some("otra.db".into());
        editada.guardar(&dir).unwrap();
        editada.formato.vista_inicial = VistaInicial::Cuentas;
        editada.formato.moneda_predeterminada = Some("COP".into());
        editada.formato.formato_fecha = FormatoFecha::Latam;
        editada.formato.formato_numero = FormatoNumero::PuntoDecimal;
        editada.apariencia.tema = "Neon".into();
        config
            .guardar_interfaz(&dir, editada.apariencia.clone(), editada.formato.clone())
            .unwrap();
        assert_eq!(config, editada);
        assert_eq!(Configuracion::cargar(&dir).unwrap(), editada);
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn guardar_base_datos_activa_respeta_apariencia_y_formato_en_disco() {
        let dir = dir_temporal("solo_base_datos");
        let mut config = Configuracion::cargar(&dir).unwrap();
        let mut editada = config.clone();
        editada.apariencia.tema = "Neon".into();
        editada.formato.formato_fecha = FormatoFecha::Latam;
        editada.guardar(&dir).unwrap();

        config
            .guardar_base_datos_activa(&dir, Some("negocio.db".into()))
            .unwrap();
        editada.base_datos_activa = Some("negocio.db".into());
        assert_eq!(config, editada);
        assert_eq!(Configuracion::cargar(&dir).unwrap(), editada);
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn tamano_fuente_acota_extremos_y_rechaza_valores_invalidos() {
        let desde_toml = |valor: &str| {
            let contenido = format!("[apariencia]\ntamano_fuente = {valor}\n");
            toml::from_str::<Configuracion>(&contenido).map(|c| c.apariencia.tamano_fuente.valor())
        };

        assert_eq!(desde_toml("8"), Ok(8));
        assert_eq!(desde_toml("21"), Ok(21));
        assert_eq!(desde_toml("32"), Ok(32));
        assert_eq!(desde_toml("4"), Ok(TamanoFuente::MIN));
        assert_eq!(desde_toml("64"), Ok(TamanoFuente::MAX));
        assert_eq!(desde_toml("17.6"), Ok(18));
        assert!(desde_toml("0").is_err());
        assert!(desde_toml("-10").is_err());
        assert!(desde_toml("\"normal\"").is_err());
    }

    #[test]
    fn vista_inicial_presupuesto_persiste_en_config_toml() {
        let dir = dir_temporal("vista_presupuesto");
        let mut cfg = Configuracion::default();
        cfg.formato.vista_inicial = VistaInicial::Presupuesto;
        cfg.guardar(&dir).unwrap();

        let recargada = Configuracion::cargar(&dir).unwrap();
        assert_eq!(recargada.formato.vista_inicial, VistaInicial::Presupuesto);
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn toml_sin_seccion_registro_usa_valores_por_defecto() {
        let dir = dir_temporal("sin_registro");
        let toml_antiguo = r#"
base_datos_activa = "principal.db"

[apariencia]
tema = "Neon"

[formato]
formato_fecha = "latam"
"#;
        fs::write(dir.archivo_config(), toml_antiguo).unwrap();

        let cfg = Configuracion::cargar(&dir).expect("Debe cargar TOML antiguo");
        assert_eq!(cfg.apariencia.tema, "Neon");
        assert_eq!(cfg.formato.formato_fecha, FormatoFecha::Latam);
        assert_eq!(cfg.registro, RegistroConfig::default());
        assert_eq!(cfg.base_datos_activa.as_deref(), Some("principal.db"));
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn guardar_preferencias_respeta_base_datos_activa_en_disco() {
        let dir = dir_temporal("preferencias");
        let mut config = Configuracion::cargar(&dir).unwrap();
        let mut en_disco = config.clone();
        en_disco.base_datos_activa = Some("personal.db".into());
        en_disco.guardar(&dir).unwrap();

        let nuevo_registro = RegistroConfig {
            nivel: NivelLog::Warn,
            archivo_habilitado: false,
            dias_retencion: DiasRetencion::nuevo(7),
        };
        config
            .guardar_preferencias(
                &dir,
                config.apariencia.clone(),
                config.formato.clone(),
                nuevo_registro.clone(),
            )
            .unwrap();

        assert_eq!(config.registro, nuevo_registro);
        assert_eq!(config.base_datos_activa.as_deref(), Some("personal.db"));
        assert_eq!(Configuracion::cargar(&dir).unwrap(), config);
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn guardar_interfaz_preserva_seccion_registro_en_disco() {
        let dir = dir_temporal("interfaz_preserva_registro");
        let mut config = Configuracion::cargar(&dir).unwrap();
        let mut en_disco = config.clone();
        en_disco.registro.nivel = NivelLog::Trace;
        en_disco.registro.dias_retencion = DiasRetencion::nuevo(21);
        en_disco.guardar(&dir).unwrap();

        let mut apariencia = config.apariencia.clone();
        apariencia.tema = "Neon".into();
        config
            .guardar_interfaz(&dir, apariencia, config.formato.clone())
            .unwrap();

        assert_eq!(config.registro.nivel, NivelLog::Trace);
        assert_eq!(config.registro.dias_retencion, DiasRetencion::nuevo(21));
        assert_eq!(Configuracion::cargar(&dir).unwrap(), config);
        fs::remove_dir_all(dir.raiz()).unwrap();
    }

    #[test]
    fn dias_retencion_en_toml_acota_extremos_y_rechaza_invalidos() {
        let desde_toml = |valor: &str| {
            let contenido = format!("[registro]\ndias_retencion = {valor}\n");
            toml::from_str::<Configuracion>(&contenido).map(|c| c.registro.dias_retencion.valor())
        };

        assert_eq!(desde_toml("1"), Ok(1));
        assert_eq!(desde_toml("14"), Ok(14));
        assert_eq!(desde_toml("365"), Ok(365));
        assert_eq!(desde_toml("900"), Ok(DiasRetencion::MAX));
        assert!(desde_toml("0").is_err());
        assert!(desde_toml("-5").is_err());
        assert!(desde_toml("\"dos semanas\"").is_err());
    }
}
