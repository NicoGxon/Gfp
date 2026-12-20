use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gfp_config::{AparienciaConfig, DirectorioApp};
use gpui_kit::component::theme::Theme;
use gpui_kit::{App, Global};

use super::fuentes::TipoFuente;
use super::temas::TemaDisponible;
use super::{fuentes, temas};

struct Archivo<T> {
    modificado: SystemTime,
    tamano: u64,
    recurso: T,
}

/// Conserva solo los archivos presentes. Los que no han cambiado no se
/// vuelven a leer ni analizar.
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
    clasificacion_fuentes: BTreeMap<String, Option<TipoFuente>>,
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
            clasificacion_fuentes: BTreeMap::new(),
            temas: Vec::new(),
            fuentes_ui: Vec::new(),
            fuentes_mono: Vec::new(),
            sistema: Theme::global(cx).clone(),
        }
    }

    /// Carga los temas y clasifica solo las fuentes necesarias en el arranque para evitar
    /// medir cientos de familias del sistema antes de abrir la ventana principal.
    pub(super) fn actualizar_inicio(
        &mut self,
        directorio: &DirectorioApp,
        config: &AparienciaConfig,
        cx: &App,
    ) {
        self.actualizar_temas(directorio);

        let disponibles = fuentes::listar_familias_sistema(cx);
        let requeridas: Vec<String> = [config.fuente_ui.as_deref(), config.fuente_mono.as_deref()]
            .into_iter()
            .flatten()
            .filter_map(|nombre| familia_disponible(&disponibles, Some(nombre)))
            .collect();

        actualizar_clasificacion(&mut self.clasificacion_fuentes, &requeridas, |familia| {
            fuentes::clasificar_familia(familia, cx)
        });
        (self.fuentes_ui, self.fuentes_mono) = particionar_fuentes(&self.clasificacion_fuentes);
        tracing::debug!(
            temas = self.temas.len(),
            fuentes_ui = self.fuentes_ui.len(),
            fuentes_mono = self.fuentes_mono.len(),
            "Catálogo inicial de apariencia preparado"
        );
    }

    /// Actualiza temas del usuario y clasifica todas las familias instaladas en el sistema,
    /// reutilizando la clasificación en caché para las que ya fueron inspeccionadas.
    pub fn actualizar(&mut self, directorio: &DirectorioApp, cx: &App) {
        self.actualizar_temas(directorio);

        let disponibles = fuentes::listar_familias_sistema(cx);
        actualizar_clasificacion(&mut self.clasificacion_fuentes, &disponibles, |familia| {
            fuentes::clasificar_familia(familia, cx)
        });
        (self.fuentes_ui, self.fuentes_mono) = particionar_fuentes(&self.clasificacion_fuentes);
        tracing::debug!(
            temas = self.temas.len(),
            fuentes_ui = self.fuentes_ui.len(),
            fuentes_mono = self.fuentes_mono.len(),
            "Catálogo de apariencia actualizado"
        );
    }

    fn actualizar_temas(&mut self, directorio: &DirectorioApp) {
        actualizar_archivos(
            &mut self.archivos_tema,
            directorio.listar_temas_usuario(),
            temas::leer,
        );

        self.temas.clone_from(&self.integrados);
        for tema in self
            .archivos_tema
            .values()
            .flat_map(|archivo| &archivo.recurso)
        {
            temas::incorporar(&mut self.temas, tema);
        }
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

fn actualizar_clasificacion(
    cache: &mut BTreeMap<String, Option<TipoFuente>>,
    disponibles: &[String],
    mut clasificar: impl FnMut(&str) -> Option<TipoFuente>,
) {
    let presentes: BTreeSet<&str> = disponibles.iter().map(String::as_str).collect();
    cache.retain(|nombre, _| presentes.contains(nombre.as_str()));
    for familia in disponibles {
        if !cache.contains_key(familia) {
            let tipo = clasificar(familia);
            cache.insert(familia.clone(), tipo);
        }
    }
}

fn particionar_fuentes(
    clasificacion: &BTreeMap<String, Option<TipoFuente>>,
) -> (Vec<String>, Vec<String>) {
    let mut ui = Vec::new();
    let mut mono = Vec::new();
    for (familia, tipo) in clasificacion {
        match tipo {
            Some(TipoFuente::Interfaz) => ui.push(familia.clone()),
            Some(TipoFuente::Monoespaciada) => mono.push(familia.clone()),
            None => {}
        }
    }
    (ui, mono)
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
    fn clasifica_reutiliza_cache_y_descarta_eliminadas() {
        let mut cache = BTreeMap::new();
        let mut llamadas = 0usize;
        let iniciales = ["DejaVu Sans", "DejaVu Sans Mono", "Noto Color Emoji"].map(String::from);

        actualizar_clasificacion(&mut cache, &iniciales, |nombre| {
            llamadas += 1;
            match nombre {
                "DejaVu Sans" => Some(TipoFuente::Interfaz),
                "DejaVu Sans Mono" => Some(TipoFuente::Monoespaciada),
                _ => None,
            }
        });
        assert_eq!(llamadas, 3);
        let (ui, mono) = particionar_fuentes(&cache);
        assert_eq!(ui, ["DejaVu Sans"]);
        assert_eq!(mono, ["DejaVu Sans Mono"]);

        // Reutiliza la caché existente, clasifica solo la nueva y borra la desinstalada.
        let siguientes = ["DejaVu Sans", "Ubuntu Mono"].map(String::from);
        actualizar_clasificacion(&mut cache, &siguientes, |nombre| {
            llamadas += 1;
            assert_eq!(nombre, "Ubuntu Mono");
            Some(TipoFuente::Monoespaciada)
        });
        assert_eq!(llamadas, 4);
        let (ui, mono) = particionar_fuentes(&cache);
        assert_eq!(ui, ["DejaVu Sans"]);
        assert_eq!(mono, ["Ubuntu Mono"]);
    }

    #[test]
    fn fuentes_ausentes_utilizan_el_sistema() {
        let familias = ["DejaVu Sans".to_owned()];
        assert_eq!(familia_disponible(&familias, None), None);
        assert_eq!(familia_disponible(&familias, Some("No existe")), None);
        assert_eq!(
            familia_disponible(&familias, Some("dejavu sans")).as_deref(),
            Some("DejaVu Sans")
        );
    }

    #[test]
    fn reutiliza_recursos_y_detecta_modificaciones_y_borrados() {
        let tmp = tempfile::tempdir().unwrap();
        let ruta = tmp.path().join("recurso.json");
        let mut cache = BTreeMap::new();
        let rutas = || Ok(vec![ruta.clone()]);
        fs::write(&ruta, "antes").unwrap();
        actualizar_archivos(&mut cache, rutas(), |_| Ok(1));
        actualizar_archivos(&mut cache, rutas(), |_| panic!("No debe volver a cargar"));
        assert_eq!(cache[&ruta].recurso, 1);
        fs::write(&ruta, "después").unwrap();
        actualizar_archivos(&mut cache, rutas(), |_| Ok(2));
        assert_eq!(cache[&ruta].recurso, 2);
        fs::remove_file(&ruta).unwrap();
        actualizar_archivos(&mut cache, Ok(vec![]), |_| unreachable!());
        assert!(cache.is_empty());
    }
}
