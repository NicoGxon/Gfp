use std::fs;
use std::path::Path;
use std::rc::Rc;

use gfp_config::AparienciaConfig;
use gpui_kit::App;
use gpui_kit::component::theme::{ThemeConfig, ThemeRegistry, ThemeSet};

const TEMAS_EMBEBIDOS_JSON: &[&str] = &[
    include_str!("../../../../assets/themes/catppuccin-mocha.json"),
    include_str!("../../../../assets/themes/catppuccin-latte.json"),
    include_str!("../../../../assets/themes/gruvbox-dark.json"),
    include_str!("../../../../assets/themes/gruvbox-light.json"),
    include_str!("../../../../assets/themes/neon.json"),
];

#[derive(Clone)]
pub struct TemaDisponible {
    pub nombre: String,
    pub es_usuario: bool,
    pub config: Rc<ThemeConfig>,
}

pub(super) fn integrados(cx: &App) -> Vec<TemaDisponible> {
    let registro = ThemeRegistry::global(cx);
    let mut temas = vec![
        TemaDisponible {
            nombre: "Light".into(),
            es_usuario: false,
            config: registro.default_light_theme().clone(),
        },
        TemaDisponible {
            nombre: "Dark".into(),
            es_usuario: false,
            config: registro.default_dark_theme().clone(),
        },
    ];
    for json in TEMAS_EMBEBIDOS_JSON {
        temas.extend(parsear(json, false).expect("Tema embebido inválido"));
    }
    temas
}

pub(super) fn leer(ruta: &Path) -> Result<Vec<TemaDisponible>, String> {
    let json = fs::read_to_string(ruta).map_err(|e| e.to_string())?;
    parsear(&json, true)
}

fn parsear(json: &str, es_usuario: bool) -> Result<Vec<TemaDisponible>, String> {
    let datos: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let configuraciones = if datos.get("themes").is_some() {
        serde_json::from_value::<ThemeSet>(datos)
            .map_err(|e| e.to_string())?
            .themes
    } else {
        vec![serde_json::from_value::<ThemeConfig>(datos).map_err(|e| e.to_string())?]
    };
    let temas: Vec<_> = configuraciones
        .into_iter()
        .filter(|cfg| !cfg.name.trim().is_empty())
        .map(|cfg| TemaDisponible {
            nombre: cfg.name.trim().to_owned(),
            es_usuario,
            config: Rc::new(cfg),
        })
        .collect();
    if temas.is_empty() {
        return Err("No hay temas con nombre".into());
    }
    Ok(temas)
}

/// Los temas de usuario reemplazan a los integrados en su misma posición.
/// El orden alfabético de los archivos determina la precedencia entre usuarios.
pub(super) fn incorporar(temas: &mut Vec<TemaDisponible>, nuevo: &TemaDisponible) {
    if let Some(actual) = temas
        .iter_mut()
        .find(|t| t.nombre.eq_ignore_ascii_case(&nuevo.nombre))
    {
        *actual = nuevo.clone();
    } else {
        temas.push(nuevo.clone());
    }
}

pub(super) fn resolver<'a>(
    temas: &'a [TemaDisponible],
    nombre: &str,
) -> Option<&'a TemaDisponible> {
    let buscar = |nombre: &str| temas.iter().find(|t| t.nombre.eq_ignore_ascii_case(nombre));
    buscar(nombre.trim())
        .or_else(|| buscar(AparienciaConfig::TEMA_PREDETERMINADO))
        .or_else(|| temas.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temas_embebidos_validos_y_respaldo_para_nombres_desconocidos() {
        let temas: Vec<_> = TEMAS_EMBEBIDOS_JSON
            .iter()
            .flat_map(|json| parsear(json, false).unwrap())
            .collect();
        let nombres: Vec<_> = temas.iter().map(|t| t.nombre.as_str()).collect();
        assert_eq!(
            nombres,
            [
                "Catppuccin Mocha",
                "Catppuccin Latte",
                "Gruvbox Dark",
                "Gruvbox Light",
                "Neon"
            ]
        );
        assert_eq!(
            resolver(&temas, "inexistente").unwrap().nombre,
            "Catppuccin Mocha"
        );
        assert_eq!(resolver(&temas, "neon").unwrap().nombre, "Neon");
    }

    #[test]
    fn los_paquetes_de_usuario_pueden_reemplazar_un_tema_sin_duplicarlo() {
        let mut temas = parsear(r#"{"name":"Neon"}"#, false).unwrap();
        let paquete = parsear(
            r#"{"name":"Paquete","themes":[{"name":"NEON"},{"name":"Azul"}]}"#,
            true,
        )
        .unwrap();
        for tema in &paquete {
            incorporar(&mut temas, tema);
        }
        assert_eq!(temas.len(), 2);
        assert!(resolver(&temas, "Neon").unwrap().es_usuario);
        assert!(parsear("{}", true).is_err());
        assert!(parsear("invalido", true).is_err());
    }
}
