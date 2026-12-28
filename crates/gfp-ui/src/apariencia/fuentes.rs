use std::collections::BTreeSet;

use gpui_kit::{App, Pixels, font, px};

const TAMANO_MEDICION: Pixels = px(16.);
const TOLERANCIA_MONO: f32 = 0.01;
const UMBRAL_DESPLAZAMIENTO_OPTICO_EM: f32 = 0.01;
const MAX_DESPLAZAMIENTO_OPTICO_EM: f32 = 0.25;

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

/// Calcula el desplazamiento vertical óptico (en unidades `em`) necesario para
/// centrar las mayúsculas de `familia` dentro de controles de una sola línea.
///
/// GPUI centra cada línea usando `ascent + descent`, lo que sube visualmente el
/// texto en fuentes cuyas métricas dejan poco o ningún margen sobre `cap_height`
/// (por ejemplo fuentes PostScript/URW Base35 como URW Gothic).
pub(super) fn desplazamiento_optico_em(familia: &str, cx: &App) -> f32 {
    let text_system = cx.text_system();
    let id = text_system.resolve_font(&font(familia.to_owned()));
    let ascent = f32::from(text_system.ascent(id, TAMANO_MEDICION));
    let descent = f32::from(text_system.descent(id, TAMANO_MEDICION));
    let cap_height = f32::from(text_system.cap_height(id, TAMANO_MEDICION));
    desplazamiento_optico_em_desde_metricas(
        ascent,
        descent,
        cap_height,
        f32::from(TAMANO_MEDICION),
    )
}

fn desplazamiento_optico_em_desde_metricas(
    ascent: f32,
    descent: f32,
    cap_height: f32,
    tamano: f32,
) -> f32 {
    if !tamano.is_finite()
        || tamano <= 0.0
        || !ascent.is_finite()
        || ascent <= 0.0
        || !descent.is_finite()
        || !cap_height.is_finite()
        || cap_height <= 0.0
    {
        return 0.0;
    }

    let desplazamiento = (cap_height + descent.abs() - ascent) / (2.0 * tamano);
    if desplazamiento < UMBRAL_DESPLAZAMIENTO_OPTICO_EM {
        0.0
    } else {
        desplazamiento.min(MAX_DESPLAZAMIENTO_OPTICO_EM)
    }
}

/// Convierte un desplazamiento óptico en `em` a píxeles seguros para un tamaño de texto dado.
pub(crate) fn desplazamiento_optico_px(desplazamiento_em: f32, tamano_texto_px: f32) -> Pixels {
    let valor = desplazamiento_em * tamano_texto_px;
    if valor.is_finite() && valor > 0.0 {
        px(valor)
    } else {
        Pixels::ZERO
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

    #[test]
    fn desplazamiento_optico_compensa_fuentes_sin_margen_superior_y_respeta_modernas() {
        // URW Gothic (UPM=1000: ascent=739, descent=-261, cap_height=739) -> +0.1305 em.
        let urw = desplazamiento_optico_em_desde_metricas(739.0, -261.0, 739.0, 1000.0);
        assert!((urw - 0.1305).abs() < 1e-4, "esperado ~0.1305, obtuvo {urw}");

        // También tolera `descent` positivo si otra plataforma cambia la convención de signo.
        let urw_pos = desplazamiento_optico_em_desde_metricas(739.0, 261.0, 739.0, 1000.0);
        assert!((urw_pos - urw).abs() < 1e-6);

        // Adwaita Sans (UPM=2048: ascent=1984, descent=-494, cap_height=1490) -> 0.
        assert_eq!(
            desplazamiento_optico_em_desde_metricas(1984.0, -494.0, 1490.0, 2048.0),
            0.0
        );

        // Noto Sans (UPM=1000: ascent=1069, descent=-293, cap_height=714) -> 0 (no sube el texto).
        assert_eq!(
            desplazamiento_optico_em_desde_metricas(1069.0, -293.0, 714.0, 1000.0),
            0.0
        );

        // Sin cap_height o con valores inválidos devuelve 0; valores extremos se acotan.
        assert_eq!(
            desplazamiento_optico_em_desde_metricas(800.0, -200.0, 0.0, 1000.0),
            0.0
        );
        assert_eq!(
            desplazamiento_optico_em_desde_metricas(f32::NAN, -200.0, 700.0, 1000.0),
            0.0
        );
        assert_eq!(
            desplazamiento_optico_em_desde_metricas(500.0, -400.0, 900.0, 1000.0),
            MAX_DESPLAZAMIENTO_OPTICO_EM
        );
    }

    #[test]
    fn desplazamiento_optico_px_convierte_valores_validos_y_descarta_invalidos() {
        let urw_14 = f32::from(desplazamiento_optico_px(0.1305, 14.0));
        assert!((urw_14 - 1.827).abs() < 1e-4);

        assert_eq!(desplazamiento_optico_px(0.0, 14.0), Pixels::ZERO);
        assert_eq!(desplazamiento_optico_px(-0.05, 14.0), Pixels::ZERO);
        assert_eq!(desplazamiento_optico_px(0.1305, 0.0), Pixels::ZERO);
        assert_eq!(desplazamiento_optico_px(0.1305, -14.0), Pixels::ZERO);
        assert_eq!(desplazamiento_optico_px(f32::NAN, 14.0), Pixels::ZERO);
        assert_eq!(desplazamiento_optico_px(0.1305, f32::INFINITY), Pixels::ZERO);
    }
}
