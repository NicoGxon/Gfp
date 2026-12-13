use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::*;

use crate::apariencia::TemaDisponible;
use crate::app::Seccion;

use super::campos::{Campos, abrir_carpeta};
use super::preferencias::{Bordes, Fecha, Numero};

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

pub(super) fn apariencia(
    campos: &Campos,
    temas: &[TemaDisponible],
    fuentes_ui: &[String],
    fuentes_mono: &[String],
    carpeta_temas: PathBuf,
    carpeta_fuentes: PathBuf,
) -> SettingPage {
    let opciones_temas: Vec<(String, String)> = temas
        .iter()
        .map(|t| {
            let etiqueta = if t.es_usuario {
                format!("{} (usuario)", t.nombre)
            } else {
                t.nombre.clone()
            };
            (t.nombre.clone(), etiqueta)
        })
        .collect();

    let mut opciones_ui: Vec<(Option<String>, String)> = vec![(None, "Sistema".to_string())];
    for nombre in fuentes_ui {
        opciones_ui.push((Some(nombre.clone()), nombre.clone()));
    }

    let mut opciones_mono: Vec<(Option<String>, String)> = vec![(None, "Sistema".to_string())];
    for nombre in fuentes_mono {
        opciones_mono.push((Some(nombre.clone()), nombre.clone()));
    }

    let interfaz = grupo(
        "Interfaz",
        &["Apariencia"],
        [
            campos
                .selector(
                    "Tema de color",
                    opciones_temas,
                    |p| p.tema.clone(),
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
            abrir_carpeta("Temas personalizados", carpeta_temas)
                .description("Carpeta para archivos de tema .json."),
        ],
    );

    let tipografia = grupo(
        "Tipografía",
        &["Apariencia", "tipografia"],
        [
            campos.selector(
                "Fuente de la interfaz",
                opciones_ui,
                |p| p.fuente_ui.clone(),
                |p, v| p.fuente_ui = v,
            ),
            campos
                .selector(
                    "Fuente monoespaciada",
                    opciones_mono,
                    |p| p.fuente_mono.clone(),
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
            abrir_carpeta("Fuentes personalizadas", carpeta_fuentes)
                .description("Carpeta para archivos de fuente .ttf y .otf."),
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
