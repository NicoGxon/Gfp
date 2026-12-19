use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gfp_config::{AparienciaConfig, DirectorioApp};
use gpui_kit::component::theme::Theme;
use gpui_kit::{App, Global};

use super::temas::TemaDisponible;
use super::{fuentes, temas};

struct Archivo<T> {
    modificado: SystemTime,
    tamano: u64,
    recurso: T,
}

/// Conserva solo los archivos presentes. Los que no han cambiado no se
/// vuelven a leer, analizar ni registrar en el motor de texto.
fn actualizar_archivos<T>(
    cache: &mut BTreeMap<PathBuf, Archivo<T>>,
    rutas: io::Result<Vec<PathBuf>>,
    cargar: impl Fn(&Path) -> Result<T, String>,
) {
    let rutas = match rutas {
        Ok(rutas) => rutas,
        Err(e) => {
            tracing::warn!(error = %e, "No se pudieron listar los recursos de apariencia");
            return;
        }
    };
    let mut anteriores = std::mem::take(cache);
    for ruta in rutas {
        let marca = ruta.metadata().and_then(|m| Ok((m.modified()?, m.len())));
        let (modificado, tamano) = match marca {
            Ok(marca) => marca,
            Err(e) => {
                tracing::warn!(
                    ruta = %ruta.display(),
                    error = %e,
                    "No se pudieron consultar los metadatos del recurso"
                );
                continue;
            }
        };
        if let Some(archivo) = anteriores.remove(&ruta)
            && (archivo.modificado, archivo.tamano) == (modificado, tamano)
        {
            cache.insert(ruta, archivo);
            continue;
        }
        match cargar(&ruta) {
            Ok(recurso) => {
                tracing::debug!(ruta = %ruta.display(), "Recurso de apariencia cargado");
                cache.insert(
                    ruta,
                    Archivo {
                        modificado,
                        tamano,
                        recurso,
                    },
                );
            }
            Err(e) => {
                tracing::warn!(
                    ruta = %ruta.display(),
                    error = %e,
                    "No se pudo cargar el recurso de apariencia"
                );
            }
        }
    }
}

/// Catálogo compartido por el arranque, el selector y la aplicación de apariencia.
pub(crate) struct CatalogoApariencia {
    integrados: Vec<TemaDisponible>,
    archivos_tema: BTreeMap<PathBuf, Archivo<Vec<TemaDisponible>>>,
    archivos_fuente: BTreeMap<PathBuf, Archivo<fuentes::Fuente>>,
    pub temas: Vec<TemaDisponible>,
    pub fuentes_ui: Vec<String>,
    pub fuentes_mono: Vec<String>,
    pub(super) sistema: Theme,
}

impl Global for CatalogoApariencia {}

impl CatalogoApariencia {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            integrados: temas::integrados(cx),
            archivos_tema: BTreeMap::new(),
            archivos_fuente: BTreeMap::new(),
            temas: Vec::new(),
            fuentes_ui: Vec::new(),
            fuentes_mono: Vec::new(),
            sistema: Theme::global(cx).clone(),
        }
    }

    pub fn actualizar(&mut self, directorio: &DirectorioApp, cx: &App) {
        actualizar_archivos(
            &mut self.archivos_tema,
            directorio.listar_temas_usuario(),
            temas::leer,
        );
        actualizar_archivos(
            &mut self.archivos_fuente,
            directorio.listar_fuentes_usuario(),
            |ruta| fuentes::registrar(ruta, cx),
        );

        self.temas.clone_from(&self.integrados);
        for tema in self
            .archivos_tema
            .values()
            .flat_map(|archivo| &archivo.recurso)
        {
            temas::incorporar(&mut self.temas, tema);
        }

        let disponibles = cx.text_system().all_font_names();
        (self.fuentes_ui, self.fuentes_mono) = separar_fuentes(
            &disponibles,
            self.archivos_fuente.values().map(|a| &a.recurso),
        );
        tracing::debug!(
            temas = self.temas.len(),
            fuentes_ui = self.fuentes_ui.len(),
            fuentes_mono = self.fuentes_mono.len(),
            "Catálogo de apariencia actualizado"
        );
    }

    pub fn resolver(&self, config: &AparienciaConfig) -> AparienciaConfig {
        let mut resuelta = config.clone();
        if let Some(tema) = temas::resolver(&self.temas, &config.tema) {
            resuelta.tema.clone_from(&tema.nombre);
        }
        resuelta.fuente_ui = familia_disponible(&self.fuentes_ui, config.fuente_ui.as_deref());
        resuelta.fuente_mono =
            familia_disponible(&self.fuentes_mono, config.fuente_mono.as_deref());
        resuelta
    }
}

fn separar_fuentes<'a>(
    disponibles: &[String],
    usuario: impl Iterator<Item = &'a fuentes::Fuente>,
) -> (Vec<String>, Vec<String>) {
    let nombres: BTreeSet<_> = disponibles.iter().map(String::as_str).collect();
    let mut ui = BTreeSet::new();
    let mut mono = BTreeSet::new();
    for fuente in usuario {
        // Usar el nombre que admite el motor, no el nombre del archivo.
        let Some(nombre) = std::iter::once(&fuente.familia)
            .chain(fuente.alternativa.iter())
            .find(|n| nombres.contains(n.as_str()))
        else {
            continue;
        };
        if fuente.mono {
            mono.insert(nombre.as_str());
        } else {
            ui.insert(nombre.as_str());
        }
    }
    let combinar = |integradas: &[&str], adicionales: BTreeSet<&str>| {
        integradas
            .iter()
            .copied()
            .filter(|n| nombres.contains(n))
            .chain(adicionales.into_iter().filter(|n| !integradas.contains(n)))
            .map(str::to_owned)
            .collect()
    };
    ui.retain(|n| !mono.contains(n) && !fuentes::FUENTES_MONO_EMBEBIDAS.contains(n));
    mono.retain(|n| !fuentes::FUENTES_UI_EMBEBIDAS.contains(n));
    (
        combinar(fuentes::FUENTES_UI_EMBEBIDAS, ui),
        combinar(fuentes::FUENTES_MONO_EMBEBIDAS, mono),
    )
}

fn familia_disponible(familias: &[String], nombre: Option<&str>) -> Option<String> {
    let nombre = nombre?.trim();
    familias
        .iter()
        .find(|f| f.eq_ignore_ascii_case(nombre))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn filtra_por_espaciado_y_nombre_registrado() {
        let fuente = |nombre: &str, mono| fuentes::Fuente {
            familia: nombre.into(),
            alternativa: None,
            mono,
        };
        let archivos = [
            fuente("Texto", false),
            fuente("Texto", false),
            fuente("No registrada", false),
            fuente("Código", true),
            fuentes::Fuente {
                alternativa: Some("Clásica".into()),
                ..fuente("Tipográfica", true)
            },
        ];
        let disponibles = ["Texto", "Código", "Clásica"].map(String::from);
        let (ui, mono) = separar_fuentes(&disponibles, archivos.iter());
        assert_eq!(ui, ["Texto"]);
        assert_eq!(mono, ["Clásica", "Código"]);
        assert!(familia_disponible(&ui, Some("Código")).is_none());
    }

    #[test]
    fn fuentes_ausentes_utilizan_el_sistema() {
        let familias = ["Radio Canada".to_owned()];
        assert_eq!(familia_disponible(&familias, None), None);
        assert_eq!(familia_disponible(&familias, Some("No existe")), None);
        assert_eq!(
            familia_disponible(&familias, Some("radio canada")).as_deref(),
            Some("Radio Canada")
        );
    }

    #[test]
    fn reutiliza_recursos_y_detecta_modificaciones_y_borrados() {
        let ruta = std::env::temp_dir().join(format!("gfp_catalogo_{}", std::process::id()));
        let mut cache = BTreeMap::new();
        let rutas = || Ok(vec![ruta.clone()]);
        fs::write(&ruta, "antes").unwrap();
        actualizar_archivos(&mut cache, rutas(), |_| Ok(1));
        actualizar_archivos(&mut cache, rutas(), |_| panic!("No debe volver a cargar"));
        assert_eq!(cache[&ruta].recurso, 1);
        fs::write(&ruta, "después").unwrap();
        actualizar_archivos(&mut cache, rutas(), |_| Ok(2));
        assert_eq!(cache[&ruta].recurso, 2);
        fs::remove_file(ruta).unwrap();
        actualizar_archivos(&mut cache, Ok(vec![]), |_| unreachable!());
        assert!(cache.is_empty());
    }
}
