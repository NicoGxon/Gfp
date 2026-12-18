use std::borrow::Cow;
use std::fs;
use std::path::Path;

use gpui_kit::App;
use ttf_parser::{Face, name_id};

pub const FUENTES_UI_EMBEBIDAS: &[&str] = &["Radio Canada", "Minipax", "Venus+", "Baskervville"];
pub const FUENTES_MONO_EMBEBIDAS: &[&str] = &[
    "Katagami Mono",
    "JetBrainsMono Nerd Font Mono",
    "FiraCode Nerd Font Mono",
];

const FUENTES_EMBEBIDAS_BYTES: &[&[u8]] = &[
    // Radio Canada
    include_bytes!("../../../../assets/fonts/radio-canada/RadioCanada-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/radio-canada/RadioCanada-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/radio-canada/RadioCanada-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/radio-canada/RadioCanada-Bold.ttf"),
    include_bytes!("../../../../assets/fonts/radio-canada/RadioCanada-Italic.ttf"),
    // Minipax
    include_bytes!("../../../../assets/fonts/minipax/Minipax-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/minipax/Minipax-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/minipax/Minipax-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/minipax/Minipax-Bold.ttf"),
    // Venus+
    include_bytes!("../../../../assets/fonts/venus/Venus+Acier.otf"),
    include_bytes!("../../../../assets/fonts/venus/Venus+Carrare.otf"),
    include_bytes!("../../../../assets/fonts/venus/Venus+Cormier.otf"),
    include_bytes!("../../../../assets/fonts/venus/Venus+Martre.otf"),
    include_bytes!("../../../../assets/fonts/venus/Venus+Plomb.otf"),
    // Baskervville
    include_bytes!("../../../../assets/fonts/baskervville/Baskervville-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/baskervville/Baskervville-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/baskervville/Baskervville-Bold.ttf"),
    // Katagami Mono
    include_bytes!("../../../../assets/fonts/katagami-mono/KatagamiMono[wght].ttf"),
    include_bytes!("../../../../assets/fonts/katagami-mono/KatagamiMono-Italic[wght].ttf"),
    // JetBrainsMono Nerd Font Mono
    include_bytes!("../../../../assets/fonts/jetbrains-mono/JetBrainsMonoNerdFontMono-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/jetbrains-mono/JetBrainsMonoNerdFontMono-Bold.ttf"),
    // FiraCode Nerd Font Mono
    include_bytes!("../../../../assets/fonts/fira-code/FiraCodeNerdFontMono-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/fira-code/FiraCodeNerdFontMono-Bold.ttf"),
];

/// Registra todas las fuentes predeterminadas embebidas en el binario.
pub fn registrar_fuentes_embebidas(cx: &mut App) {
    let fuentes: Vec<Cow<'static, [u8]>> = FUENTES_EMBEBIDAS_BYTES
        .iter()
        .map(|bytes| Cow::Borrowed(*bytes))
        .collect();

    match cx.text_system().add_fonts(fuentes) {
        Ok(()) => {
            tracing::debug!(
                total = FUENTES_EMBEBIDAS_BYTES.len(),
                "Fuentes embebidas registradas"
            );
        }
        Err(err) => {
            tracing::warn!(
                error = %err,
                "No se pudieron registrar algunas fuentes embebidas"
            );
        }
    }
}

pub(super) struct Fuente {
    pub familia: String,
    pub alternativa: Option<String>,
    pub mono: bool,
}

fn identificar(bytes: &[u8]) -> Option<Fuente> {
    let cara = Face::parse(bytes, 0).ok()?;
    let nombre = |id| {
        cara.names()
            .into_iter()
            .filter(|n| n.name_id == id)
            .filter_map(|n| n.to_string())
            .find(|n| !n.trim().is_empty())
    };
    let clasica = nombre(name_id::FAMILY);
    let familia = nombre(name_id::TYPOGRAPHIC_FAMILY).or_else(|| clasica.clone())?;
    // No todas las fuentes personalizadas declaran correctamente el paso fijo.
    // Los dígitos por sí solos también pueden ser tabulares en una proporcional.
    let ancho = |c| cara.glyph_hor_advance(cara.glyph_index(c)?);
    let m = ancho('m')?;
    let mono = cara.is_monospaced()
        || ['i', 'W', '0', ' ']
            .into_iter()
            .all(|c| ancho(c) == Some(m));
    let alternativa = clasica.filter(|n| n != &familia);
    Some(Fuente {
        familia,
        alternativa,
        mono,
    })
}

pub(super) fn registrar(ruta: &Path, cx: &App) -> Result<Fuente, String> {
    let bytes = fs::read(ruta).map_err(|e| e.to_string())?;
    let fuente = identificar(&bytes).ok_or("Fuente inválida o sin familia de texto compatible")?;
    cx.text_system()
        .add_fonts(vec![Cow::Owned(bytes)])
        .map_err(|e| e.to_string())?;
    Ok(fuente)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn las_familias_embebidas_coinciden_con_el_selector() {
        let nombres: BTreeSet<_> = FUENTES_EMBEBIDAS_BYTES
            .iter()
            .map(|datos| {
                let fuente = identificar(datos).expect("Fuente embebida inválida");
                assert_eq!(
                    fuente.mono,
                    FUENTES_MONO_EMBEBIDAS.contains(&fuente.familia.as_str()),
                    "{}",
                    fuente.familia
                );
                fuente.familia
            })
            .collect();
        let esperadas = FUENTES_UI_EMBEBIDAS
            .iter()
            .chain(FUENTES_MONO_EMBEBIDAS)
            .map(|n| n.to_string())
            .collect();
        assert_eq!(nombres, esperadas);
    }

    #[test]
    fn rechaza_fuentes_invalidas() {
        assert!(identificar(b"esto no es una fuente").is_none());
    }
}
