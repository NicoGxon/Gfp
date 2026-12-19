use std::fs;
use std::path::Path;
use std::rc::Rc;

use gfp_config::AparienciaConfig;
use gpui_kit::App;
use gpui_kit::component::theme::{ThemeConfig, ThemeRegistry, ThemeSet};

const TEMAS_EMBEBIDOS_JSON: &[&str] = &[
    include_str!("../../../../assets/themes/catppuccin-mocha.json"),
    include_str!("../../../../assets/themes/catppuccin-macchiato.json"),
    include_str!("../../../../assets/themes/catppuccin-frappe.json"),
    include_str!("../../../../assets/themes/catppuccin-latte.json"),
    include_str!("../../../../assets/themes/gruvbox-dark.json"),
    include_str!("../../../../assets/themes/gruvbox-light.json"),
    include_str!("../../../../assets/themes/kanagawa.json"),
    include_str!("../../../../assets/themes/nord.json"),
    include_str!("../../../../assets/themes/one.json"),
    include_str!("../../../../assets/themes/ayu.json"),
    include_str!("../../../../assets/themes/tokyo-night.json"),
    include_str!("../../../../assets/themes/dracula.json"),
    include_str!("../../../../assets/themes/rose-pine.json"),
    include_str!("../../../../assets/themes/solarized.json"),
    include_str!("../../../../assets/themes/everforest.json"),
    include_str!("../../../../assets/themes/monokai.json"),
    include_str!("../../../../assets/themes/neon.json"),
];

#[derive(Clone)]
pub struct TemaDisponible {
    pub nombre: String,
    pub es_usuario: bool,
    pub config: Rc<ThemeConfig>,
}

impl TemaDisponible {
    pub fn es_oscuro(&self) -> bool {
        self.config.mode.is_dark()
    }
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
    use std::collections::HashSet;

    use super::*;

    const TOKENS_REQUERIDOS: &[&str] = &[
        "background",
        "foreground",
        "border",
        "input.border",
        "ring",
        "primary.background",
        "primary.hover.background",
        "primary.active.background",
        "primary.foreground",
        "secondary.background",
        "secondary.hover.background",
        "secondary.active.background",
        "secondary.foreground",
        "muted.background",
        "muted.foreground",
        "accent.background",
        "accent.foreground",
        "popover.background",
        "popover.foreground",
        "sidebar.background",
        "sidebar.foreground",
        "sidebar.border",
        "sidebar.accent.background",
        "sidebar.accent.foreground",
        "sidebar.primary.background",
        "sidebar.primary.foreground",
        "title_bar.background",
        "title_bar.border",
        "table.background",
        "table.head.background",
        "table.head.foreground",
        "table.even.background",
        "table.hover.background",
        "table.row.border",
        "list.background",
        "list.hover.background",
        "list.active.background",
        "list.active.border",
        "danger.background",
        "danger.hover.background",
        "danger.active.background",
        "danger.foreground",
        "success.background",
        "success.hover.background",
        "success.active.background",
        "success.foreground",
        "warning.background",
        "warning.hover.background",
        "warning.active.background",
        "warning.foreground",
        "info.background",
        "info.foreground",
        "chart.5",
    ];

    fn entradas_json_embebidos() -> Vec<serde_json::Value> {
        TEMAS_EMBEBIDOS_JSON
            .iter()
            .flat_map(|json| {
                let valor: serde_json::Value =
                    serde_json::from_str(json).expect("JSON de tema embebido inválido");
                if let Some(temas) = valor.get("themes").and_then(|v| v.as_array()) {
                    temas.clone()
                } else {
                    vec![valor]
                }
            })
            .collect()
    }

    fn parsear_hex_rgb(hex: &str) -> Result<(u8, u8, u8), String> {
        let cuerpo = hex
            .strip_prefix('#')
            .ok_or_else(|| format!("Color sin prefijo '#': {hex}"))?;
        if cuerpo.len() != 6 && cuerpo.len() != 8 {
            return Err(format!("Longitud de color hex inválida: {hex}"));
        }
        let canal = |rango: std::ops::Range<usize>| {
            u8::from_str_radix(&cuerpo[rango], 16)
                .map_err(|_| format!("Dígito hex inválido en: {hex}"))
        };
        Ok((canal(0..2)?, canal(2..4)?, canal(4..6)?))
    }

    fn luminancia_relativa(hex: &str) -> f64 {
        let (r, g, b) = parsear_hex_rgb(hex).expect("Hex válido");
        let lineal = |c: u8| {
            let s = f64::from(c) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lineal(r) + 0.7152 * lineal(g) + 0.0722 * lineal(b)
    }

    fn ratio_contraste(a: &str, b: &str) -> f64 {
        let la = luminancia_relativa(a);
        let lb = luminancia_relativa(b);
        let (mayor, menor) = if la >= lb { (la, lb) } else { (lb, la) };
        (mayor + 0.05) / (menor + 0.05)
    }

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
                "Catppuccin Macchiato",
                "Catppuccin Frappé",
                "Catppuccin Latte",
                "Gruvbox Dark",
                "Gruvbox Light",
                "Kanagawa Wave",
                "Kanagawa Dragon",
                "Kanagawa Lotus",
                "Nord",
                "Nord Light",
                "One Dark",
                "One Dark Pro",
                "One Light",
                "Ayu Dark",
                "Ayu Mirage",
                "Ayu Light",
                "Tokyo Night",
                "Tokyo Night Light",
                "Dracula",
                "Rosé Pine",
                "Rosé Pine Dawn",
                "Solarized Dark",
                "Solarized Light",
                "Everforest Dark",
                "Everforest Light",
                "Monokai Pro",
                "Neon"
            ]
        );
        assert_eq!(
            resolver(&temas, "inexistente").unwrap().nombre,
            "Catppuccin Mocha"
        );
        assert_eq!(resolver(&temas, "neon").unwrap().nombre, "Neon");
        assert_eq!(
            resolver(&temas, "one dark pro").unwrap().nombre,
            "One Dark Pro"
        );
    }

    #[test]
    fn temas_embebidos_tienen_nombres_unicos_tokens_completos_y_contraste_legible() {
        let entradas = entradas_json_embebidos();
        let mut nombres_vistos = HashSet::new();

        for entrada in &entradas {
            let nombre = entrada
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .expect("Todo tema embebido debe tener nombre");

            assert!(
                nombres_vistos.insert(nombre.to_ascii_lowercase()),
                "Nombre de tema duplicado: {nombre}"
            );

            let modo = entrada
                .get("mode")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("Falta 'mode' en {nombre}"));
            assert!(
                matches!(modo, "dark" | "light"),
                "Modo inválido '{modo}' en {nombre}"
            );

            let colores = entrada
                .get("colors")
                .and_then(|v| v.as_object())
                .unwrap_or_else(|| panic!("Falta objeto 'colors' en {nombre}"));

            let color = |clave: &str| -> &str {
                colores
                    .get(clave)
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| panic!("Falta el token '{clave}' en {nombre}"))
            };

            for &token in TOKENS_REQUERIDOS {
                let hex = color(token);
                parsear_hex_rgb(hex)
                    .unwrap_or_else(|e| panic!("Token '{token}' inválido en {nombre}: {e}"));
            }

            let lum_fondo = luminancia_relativa(color("background"));
            if modo == "dark" {
                assert!(
                    lum_fondo < 0.25,
                    "Tema oscuro '{nombre}' tiene fondo demasiado claro (L={lum_fondo:.3})"
                );
            } else {
                assert!(
                    lum_fondo > 0.50,
                    "Tema claro '{nombre}' tiene fondo demasiado oscuro (L={lum_fondo:.3})"
                );
            }

            // Texto principal sobre superficies principales (WCAG AA >= 4.5).
            for (fondo, texto) in [
                ("background", "foreground"),
                ("secondary.background", "secondary.foreground"),
                ("popover.background", "popover.foreground"),
                ("sidebar.background", "sidebar.foreground"),
                ("table.background", "foreground"),
                ("table.even.background", "foreground"),
            ] {
                let ratio = ratio_contraste(color(fondo), color(texto));
                assert!(
                    ratio >= 4.5,
                    "Contraste insuficiente en '{nombre}' para {texto} sobre {fondo}: {ratio:.2}"
                );
            }

            // Texto secundario y encabezados (legible >= 3.5).
            for (fondo, texto) in [
                ("background", "muted.foreground"),
                ("table.head.background", "table.head.foreground"),
                ("accent.background", "accent.foreground"),
                ("sidebar.accent.background", "sidebar.accent.foreground"),
            ] {
                let ratio = ratio_contraste(color(fondo), color(texto));
                assert!(
                    ratio >= 3.5,
                    "Contraste insuficiente en '{nombre}' para {texto} sobre {fondo}: {ratio:.2}"
                );
            }

            // Botones/etiquetas de acción y semántica financiera (mínimo UI >= 2.5 para amarillos claros y >= 3.0 en el resto).
            for (fondo, texto, minimo) in [
                ("primary.background", "primary.foreground", 3.0),
                ("sidebar.primary.background", "sidebar.primary.foreground", 3.0),
                ("danger.background", "danger.foreground", 3.0),
                ("success.background", "success.foreground", 3.0),
                ("info.background", "info.foreground", 3.0),
                ("warning.background", "warning.foreground", 2.5),
            ] {
                let ratio = ratio_contraste(color(fondo), color(texto));
                assert!(
                    ratio >= minimo,
                    "Contraste insuficiente en '{nombre}' para {texto} sobre {fondo}: {ratio:.2} (mínimo {minimo})"
                );
            }

            // Indicadores semánticos (ingresos, gastos, transferencias, pendientes) visibles sobre el fondo.
            for (indicador, minimo) in [
                ("primary.background", 3.0),
                ("danger.background", 3.0),
                ("success.background", 2.8),
                ("warning.background", 2.2),
                ("info.background", 3.0),
                ("chart.5", 3.0),
            ] {
                let ratio = ratio_contraste(color("background"), color(indicador));
                assert!(
                    ratio >= minimo,
                    "Indicador '{indicador}' poco visible sobre 'background' en '{nombre}': {ratio:.2} (mínimo {minimo})"
                );
            }
        }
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
