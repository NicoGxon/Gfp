use std::borrow::Cow;
use std::collections::HashSet;
use std::fs;
use std::rc::Rc;

use gfp_config::{AparienciaConfig, DirectorioApp};
use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeRegistry, ThemeSet};
use gpui_kit::{px, App};

pub const FUENTES_UI_EMBEBIDAS: &[&str] = &["Radio Canada", "Minipax", "Venus+"];
pub const FUENTES_MONO_EMBEBIDAS: &[&str] = &["Katagami Mono"];

const FUENTES_EMBEBIDAS_BYTES: &[&[u8]] = &[
    // Radio Canada
    include_bytes!("../../../assets/fonts/radio-canada/RadioCanada-Regular.ttf"),
    include_bytes!("../../../assets/fonts/radio-canada/RadioCanada-Medium.ttf"),
    include_bytes!("../../../assets/fonts/radio-canada/RadioCanada-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/radio-canada/RadioCanada-Bold.ttf"),
    include_bytes!("../../../assets/fonts/radio-canada/RadioCanada-Italic.ttf"),
    // Minipax
    include_bytes!("../../../assets/fonts/minipax/Minipax-Regular.ttf"),
    include_bytes!("../../../assets/fonts/minipax/Minipax-Medium.ttf"),
    include_bytes!("../../../assets/fonts/minipax/Minipax-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/minipax/Minipax-Bold.ttf"),
    // Venus+
    include_bytes!("../../../assets/fonts/venus/Venus+Acier.otf"),
    include_bytes!("../../../assets/fonts/venus/Venus+Carrare.otf"),
    include_bytes!("../../../assets/fonts/venus/Venus+Cormier.otf"),
    include_bytes!("../../../assets/fonts/venus/Venus+Martre.otf"),
    include_bytes!("../../../assets/fonts/venus/Venus+Plomb.otf"),
    // Katagami Mono
    include_bytes!("../../../assets/fonts/katagami-mono/KatagamiMono[wght].ttf"),
    include_bytes!("../../../assets/fonts/katagami-mono/KatagamiMono-Italic[wght].ttf"),
];

const TEMAS_EMBEBIDOS_JSON: &[&str] = &[
    include_str!("../../../assets/themes/catppuccin-mocha.json"),
    include_str!("../../../assets/themes/catppuccin-latte.json"),
    include_str!("../../../assets/themes/gruvbox-dark.json"),
    include_str!("../../../assets/themes/gruvbox-light.json"),
    include_str!("../../../assets/themes/neon.json"),
];

#[derive(Clone)]
pub struct TemaDisponible {
    pub nombre: String,
    pub es_usuario: bool,
    pub config: Rc<ThemeConfig>,
}

/// Registra todas las fuentes predeterminadas embebidas en el binario.
pub fn registrar_fuentes_embebidas(cx: &mut App) {
    let fuentes: Vec<Cow<'static, [u8]>> = FUENTES_EMBEBIDAS_BYTES
        .iter()
        .map(|bytes| Cow::Borrowed(*bytes))
        .collect();

    if let Err(err) = cx.text_system().add_fonts(fuentes) {
        eprintln!("Advertencia: no se pudieron registrar algunas fuentes embebidas: {err}");
    }
}

/// Registra los archivos `.ttf`/`.otf` que el usuario haya colocado en `<raiz>/fonts/`
/// y devuelve los nombres de las familias detectadas en GPUI.
pub fn registrar_fuentes_usuario(directorio: &DirectorioApp, cx: &mut App) -> Vec<String> {
    let Ok(rutas) = directorio.listar_fuentes_usuario() else {
        return Vec::new();
    };
    if rutas.is_empty() {
        return Vec::new();
    }

    let antes: HashSet<String> = cx.text_system().all_font_names().into_iter().collect();

    let mut bytes_usuario: Vec<Cow<'static, [u8]>> = Vec::new();
    for ruta in rutas {
        match fs::read(&ruta) {
            Ok(data) => bytes_usuario.push(Cow::Owned(data)),
            Err(err) => {
                eprintln!(
                    "Advertencia: no se pudo leer la fuente '{}': {err}",
                    ruta.display()
                );
            }
        }
    }

    if bytes_usuario.is_empty() {
        return Vec::new();
    }

    if let Err(err) = cx.text_system().add_fonts(bytes_usuario) {
        eprintln!("Advertencia: error registrando fuentes de usuario: {err}");
        return Vec::new();
    }

    let mut nuevas: Vec<String> = cx
        .text_system()
        .all_font_names()
        .into_iter()
        .filter(|nombre| !antes.contains(nombre))
        .collect();
    nuevas.sort();
    nuevas.dedup();
    nuevas
}

/// Construye el catálogo completo de temas: Light/Dark nativos, los 5 embebidos y los `.json` del usuario.
pub fn cargar_catalogo_temas(directorio: &DirectorioApp, cx: &App) -> Vec<TemaDisponible> {
    let mut temas = Vec::new();
    let registry = ThemeRegistry::global(cx);

    temas.push(TemaDisponible {
        nombre: "Light".to_string(),
        es_usuario: false,
        config: registry.default_light_theme().clone(),
    });
    temas.push(TemaDisponible {
        nombre: "Dark".to_string(),
        es_usuario: false,
        config: registry.default_dark_theme().clone(),
    });

    for json in TEMAS_EMBEBIDOS_JSON {
        for cfg in parsear_temas_json(json) {
            let nombre = cfg.name.to_string();
            if !nombre.is_empty() {
                temas.push(TemaDisponible {
                    nombre,
                    es_usuario: false,
                    config: Rc::new(cfg),
                });
            }
        }
    }

    if let Ok(archivos) = directorio.listar_temas_usuario() {
        for ruta in archivos {
            match fs::read_to_string(&ruta) {
                Ok(contenido) => {
                    let parsed = parsear_temas_json(&contenido);
                    if parsed.is_empty() {
                        eprintln!(
                            "Advertencia: el archivo de tema '{}' no tiene un formato JSON válido.",
                            ruta.display()
                        );
                    }
                    for cfg in parsed {
                        let nombre = cfg.name.to_string();
                        if nombre.is_empty() {
                            continue;
                        }
                        if let Some(existente) = temas
                            .iter_mut()
                            .find(|t| t.nombre.eq_ignore_ascii_case(&nombre))
                        {
                            existente.config = Rc::new(cfg);
                            existente.es_usuario = true;
                        } else {
                            temas.push(TemaDisponible {
                                nombre,
                                es_usuario: true,
                                config: Rc::new(cfg),
                            });
                        }
                    }
                }
                Err(err) => {
                    eprintln!(
                        "Advertencia: no se pudo leer el tema '{}': {err}",
                        ruta.display()
                    );
                }
            }
        }
    }

    temas
}

fn parsear_temas_json(contenido: &str) -> Vec<ThemeConfig> {
    if let Ok(set) = serde_json::from_str::<ThemeSet>(contenido) {
        if !set.themes.is_empty() {
            return set.themes;
        }
    }
    if let Ok(single) = serde_json::from_str::<ThemeConfig>(contenido) {
        if !single.name.is_empty() {
            return vec![single];
        }
    }
    Vec::new()
}

/// Aplica el tema, fuentes, tamaño de fuente y radios de borde sobre el `Theme` global de GPUI.
pub fn aplicar_apariencia(
    apariencia: &AparienciaConfig,
    temas: &[TemaDisponible],
    cx: &mut App,
) {
    let tema_config = temas
        .iter()
        .find(|t| t.nombre.eq_ignore_ascii_case(&apariencia.tema))
        .or_else(|| {
            temas
                .iter()
                .find(|t| t.nombre.eq_ignore_ascii_case("Catppuccin Mocha"))
        })
        .or_else(|| temas.first())
        .map(|t| t.config.clone());

    let (radius, radius_lg) = apariencia.estilo_bordes.radio_px();
    let font_size = apariencia.tamano_fuente.pixeles();
    let fuente_ui = apariencia.fuente_ui.clone();
    let fuente_mono = apariencia.fuente_mono.clone();

    Theme::update(cx, |theme| {
        if let Some(cfg) = tema_config {
            theme.apply_config(&cfg);
        }

        if let Some(ref ui) = fuente_ui {
            if !ui.trim().is_empty() {
                theme.font_family = ui.clone().into();
            }
        }
        if let Some(ref mono) = fuente_mono {
            if !mono.trim().is_empty() {
                theme.mono_font_family = mono.clone().into();
            }
        }

        theme.font_size = px(font_size);
        theme.radius = px(radius);
        theme.radius_lg = px(radius_lg);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_los_temas_embebidos_se_parsean_correctamente() {
        let mut nombres = Vec::new();
        for json in TEMAS_EMBEBIDOS_JSON {
            let parsed = parsear_temas_json(json);
            assert_eq!(parsed.len(), 1, "Cada archivo JSON embebido debe tener 1 tema");
            assert!(!parsed[0].name.is_empty());
            nombres.push(parsed[0].name.to_string());
        }

        assert_eq!(
            nombres,
            vec![
                "Catppuccin Mocha",
                "Catppuccin Latte",
                "Gruvbox Dark",
                "Gruvbox Light",
                "Neon",
            ]
        );
    }

    #[test]
    fn fuentes_embebidas_no_estan_vacias() {
        assert_eq!(FUENTES_EMBEBIDAS_BYTES.len(), 16);
        for bytes in FUENTES_EMBEBIDAS_BYTES {
            assert!(!bytes.is_empty());
        }
    }
}
