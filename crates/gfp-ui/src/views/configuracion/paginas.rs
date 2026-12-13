use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::*;

use crate::app::Seccion;

use super::campos::{Campos, abrir_carpeta};
use super::preferencias::{Bordes, Fecha, FuenteMono, FuenteUi, Numero, Tema};

/// El buscador de GPUI solo indexa los campos, no los títulos de navegación.
fn grupo(
    titulo: &'static str,
    palabras: &[&'static str],
    campos: impl IntoIterator<Item = SettingItem>,
) -> SettingGroup {
    SettingGroup::new()
        .title(titulo)
        .items(campos.into_iter().map(|mut campo| {
            match &mut campo {
                SettingItem::Item { keywords, .. } | SettingItem::Element { keywords, .. } => {
                    keywords.push(titulo.into());
                    keywords.extend(palabras.iter().copied().map(SharedString::from));
                }
            }
            campo
        }))
}

pub(super) fn apariencia(campos: &Campos, fuentes: PathBuf) -> SettingPage {
    let interfaz = grupo(
        "Interfaz",
        &["Apariencia"],
        [
            campos
                .selector(
                    "Tema de color",
                    [
                        (Tema::Light, "Light"),
                        (Tema::Dark, "Dark"),
                        (Tema::CatppuccinMocha, "Catppuccin Mocha"),
                        (Tema::CatppuccinLatte, "Catppuccin Latte"),
                        (Tema::GruvboxDark, "Gruvbox Dark"),
                        (Tema::GruvboxLight, "Gruvbox Light"),
                        (Tema::Neon, "Neon"),
                    ],
                    |p| p.tema,
                    |p, v| p.tema = v,
                )
                .description("Paleta de colores de la aplicación."),
            campos
                .selector(
                    "Estilo de bordes",
                    [
                        (Bordes::Cuadrado, "Cuadrado"),
                        (Bordes::Estandar, "Estándar"),
                        (Bordes::Redondeado, "Redondeado"),
                    ],
                    |p| p.bordes,
                    |p, v| p.bordes = v,
                )
                .description("Forma de las esquinas en botones y paneles."),
        ],
    );

    let tipografia = grupo(
        "Tipografía",
        &["Apariencia", "tipografia"],
        [
            campos.selector(
                "Fuente de la interfaz",
                [
                    (FuenteUi::Predeterminada, "Predeterminada"),
                    (FuenteUi::Inter, "Inter"),
                    (FuenteUi::Personalizada, "Personalizada (.ttf)"),
                ],
                |p| p.fuente_ui,
                |p, v| p.fuente_ui = v,
            ),
            campos
                .selector(
                    "Fuente monoespaciada",
                    [
                        (FuenteMono::Predeterminada, "Predeterminada"),
                        (FuenteMono::JetBrainsMono, "JetBrains Mono"),
                    ],
                    |p| p.fuente_mono,
                    |p, v| p.fuente_mono = v,
                )
                .description("Mantiene alineadas las columnas de importes."),
            campos.selector(
                "Tamaño de fuente",
                [
                    (14, "Pequeño · 14 px"),
                    (16, "Normal · 16 px"),
                    (18, "Grande · 18 px"),
                ],
                |p| p.tamano_px,
                |p, v| p.tamano_px = v,
            ),
            abrir_carpeta("Fuentes personalizadas", fuentes)
                .description("Carpeta para archivos de fuente .ttf."),
        ],
    );

    SettingPage::new("Apariencia")
        .icon(IconName::Palette)
        .default_open(true)
        .groups([interfaz, tipografia])
}

pub(super) fn general(campos: &Campos, monedas: &[String]) -> SettingPage {
    let inicio = grupo(
        "Inicio",
        &["General"],
        [
            campos
                .selector(
                    "Vista inicial",
                    Seccion::TODAS.map(|s| (s, s.etiqueta())),
                    |p| p.vista_inicial,
                    |p, v| p.vista_inicial = v,
                )
                .description("Sección que se muestra al abrir la aplicación."),
            campos.interruptor(
                "Iniciar con la barra lateral colapsada",
                |p| p.barra_colapsada,
                |p, v| p.barra_colapsada = v,
            ),
        ],
    );

    let formato = grupo(
        "Formato",
        &["General"],
        [
            campos.selector(
                "Formato de fecha",
                [
                    (Fecha::Iso, "YYYY-MM-DD"),
                    (Fecha::Latam, "DD/MM/YYYY"),
                    (Fecha::Usa, "MM/DD/YYYY"),
                ],
                |p| p.fecha,
                |p, v| p.fecha = v,
            ),
            campos
                .selector(
                    "Formato numérico",
                    [
                        (Numero::PuntoDecimal, "1,234.56"),
                        (Numero::ComaDecimal, "1.234,56"),
                    ],
                    |p| p.numero,
                    |p, v| p.numero = v,
                )
                .description("Separadores de miles y decimales en los importes."),
            moneda_predeterminada(campos, monedas),
        ],
    );

    SettingPage::new("General")
        .icon(IconName::SlidersHorizontal)
        .groups([inicio, formato])
}

fn moneda_predeterminada(campos: &Campos, monedas: &[String]) -> SettingItem {
    let titulo = "Moneda predeterminada";
    if monedas.is_empty() {
        return SettingItem::new(
            titulo,
            SettingField::render(|_, _, cx| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Sin monedas")
            }),
        )
        .description("Añade una moneda en Catálogos para poder elegirla.");
    }

    campos.selector(
        titulo,
        monedas
            .iter()
            .map(|codigo| (Some(codigo.clone()), codigo.clone())),
        |p| p.moneda.clone(),
        |p, v| p.moneda = v,
    )
}
