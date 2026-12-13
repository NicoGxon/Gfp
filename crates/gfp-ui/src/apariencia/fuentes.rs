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

    if let Err(err) = cx.text_system().add_fonts(fuentes) {
        eprintln!("Advertencia: no se pudieron registrar algunas fuentes embebidas: {err}");
    }
}

/// Leer la familia desde el archivo también funciona si ya estaba instalada
/// en el sistema o si varias variantes comparten el mismo nombre.
fn familia(bytes: &[u8]) -> Option<String> {
    let cara = Face::parse(bytes, 0).ok()?;
    [name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]
        .into_iter()
        .find_map(|id| {
            cara.names()
                .into_iter()
                .filter(|nombre| nombre.name_id == id)
                .filter_map(|nombre| nombre.to_string())
                .find(|nombre| !nombre.trim().is_empty())
        })
}

pub(super) fn registrar(ruta: &Path, cx: &App) -> Result<String, String> {
    let bytes = fs::read(ruta).map_err(|e| e.to_string())?;
    let nombre = familia(&bytes).ok_or("Fuente inválida o sin nombre de familia")?;
    cx.text_system()
        .add_fonts(vec![Cow::Owned(bytes)])
        .map_err(|e| e.to_string())?;
    Ok(nombre)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn las_familias_embebidas_coinciden_con_el_selector() {
        let nombres: BTreeSet<_> = FUENTES_EMBEBIDAS_BYTES
            .iter()
            .map(|datos| familia(datos).expect("Fuente embebida inválida"))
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
        assert_eq!(familia(b"esto no es una fuente"), None);
    }
}
