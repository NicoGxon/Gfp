use std::collections::BTreeSet;

use gpui_kit::{App, Pixels, font, px};

const TAMANO_MEDICION: Pixels = px(16.);
const TOLERANCIA_MONO: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TipoFuente {
    Interfaz,
    Monoespaciada,
}

/// Devuelve los nombres únicos de familias de fuentes instaladas en el sistema,
/// excluyendo nombres vacíos y familias internas del sistema operativo (p. ej. `.SF NS`).
pub(super) fn listar_familias_sistema(cx: &App) -> Vec<String> {
    filtrar_familias(cx.text_system().all_font_names())
}

fn filtrar_familias(familias: impl IntoIterator<Item = String>) -> Vec<String> {
    let unicas: BTreeSet<String> = familias
        .into_iter()
        .filter_map(|nombre| {
            let limpio = nombre.trim();
            if limpio.is_empty() || limpio.starts_with('.') {
                return None;
            }
            Some(limpio.to_owned())
        })
        .collect();
    unicas.into_iter().collect()
}

/// Clasifica una familia del sistema en interfaz (proporcional) o monoespaciada
/// midiendo el avance horizontal de glifos de referencia en el motor de texto de GPUI.
///
/// Devuelve `None` si la familia no contiene glifos básicos latinos y numéricos
/// (por ejemplo fuentes exclusivas de iconos, símbolos o emojis).
pub(super) fn clasificar_familia(familia: &str, cx: &App) -> Option<TipoFuente> {
    let text_system = cx.text_system();
    let id = text_system.resolve_font(&font(familia.to_owned()));
    clasificar_por_avances(|ch| {
        text_system
            .advance(id, TAMANO_MEDICION, ch)
            .ok()
            .map(|tamano| f32::from(tamano.width))
    })
}

fn clasificar_por_avances(mut avance: impl FnMut(char) -> Option<f32>) -> Option<TipoFuente> {
    let valido = |ancho: Option<f32>| ancho.filter(|w| w.is_finite() && *w > 0.0);

    let _ = valido(avance('a'))?;
    let m = valido(avance('m'))?;
    let muestras = [
        valido(avance('i'))?,
        valido(avance('W'))?,
        valido(avance('0'))?,
        valido(avance(' '))?,
    ];

    if muestras
        .into_iter()
        .all(|w| (w - m).abs() <= TOLERANCIA_MONO)
    {
        Some(TipoFuente::Monoespaciada)
    } else {
        Some(TipoFuente::Interfaz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtra_familias_internas_vacias_y_duplicadas_en_orden() {
        let entrada = [
            "Ubuntu",
            ".SystemUIFont",
            ".SF NS",
            "",
            "   ",
            "DejaVu Sans",
            "Ubuntu",
            "  Inter  ",
        ]
        .map(String::from);

        assert_eq!(
            filtrar_familias(entrada),
            vec!["DejaVu Sans", "Inter", "Ubuntu"]
        );
    }

    #[test]
    fn clasifica_proporcional_monoespaciada_y_excluye_sin_glifos_basicos() {
        let proporcional = clasificar_por_avances(|c| match c {
            'a' => Some(8.5),
            'm' => Some(13.2),
            'i' => Some(4.1),
            'W' => Some(14.8),
            '0' => Some(9.0),
            ' ' => Some(4.5),
            _ => None,
        });
        assert_eq!(proporcional, Some(TipoFuente::Interfaz));

        let monoespaciada = clasificar_por_avances(|c| match c {
            'a' | 'm' | 'i' | 'W' | '0' | ' ' => Some(9.6),
            _ => None,
        });
        assert_eq!(monoespaciada, Some(TipoFuente::Monoespaciada));

        // Tolera ligeras diferencias de redondeo en punto flotante.
        let mono_con_redondeo = clasificar_por_avances(|c| match c {
            'm' => Some(9.600),
            'i' => Some(9.605),
            'a' | 'W' | '0' | ' ' => Some(9.596),
            _ => None,
        });
        assert_eq!(mono_con_redondeo, Some(TipoFuente::Monoespaciada));

        // Fuentes de símbolos o emojis sin dígitos/letras latinas se excluyen.
        let sin_digitos = clasificar_por_avances(|c| (c != '0').then_some(10.0));
        assert_eq!(sin_digitos, None);

        // Avances no positivos o no finitos se descartan.
        let invalida = clasificar_por_avances(|c| match c {
            'm' => Some(0.0),
            _ => Some(8.0),
        });
        assert_eq!(invalida, None);
    }
}
