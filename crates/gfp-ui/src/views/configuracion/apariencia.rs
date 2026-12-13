use gfp_config::{DirectorioApp, EstiloBordes, TamanoFuente};
use gpui_kit::assets::IconName;
use gpui_kit::component::setting::SettingPage;

use crate::apariencia::CatalogoApariencia;

use super::campos::{Campos, abrir_carpeta, grupo};

pub(super) fn pagina(
    campos: &Campos,
    catalogo: &CatalogoApariencia,
    directorio: &DirectorioApp,
) -> SettingPage {
    let opciones_temas = catalogo
        .temas
        .iter()
        .map(|t| {
            let etiqueta = if t.es_usuario {
                format!("{} (usuario)", t.nombre)
            } else {
                t.nombre.clone()
            };
            (t.nombre.clone(), etiqueta)
        })
        .collect::<Vec<_>>();

    let opciones_fuente = |familias: &[String]| {
        std::iter::once((None, "Sistema".to_owned()))
            .chain(
                familias
                    .iter()
                    .map(|nombre| (Some(nombre.clone()), nombre.clone())),
            )
            .collect::<Vec<_>>()
    };

    let interfaz = grupo(
        "Interfaz",
        &["Apariencia"],
        [
            campos
                .selector(
                    "Tema de color",
                    opciones_temas,
                    |p| p.apariencia.tema.clone(),
                    |p, v| p.apariencia.tema = v,
                )
                .description("Paleta de colores de la aplicación."),
            campos
                .selector(
                    "Estilo de bordes",
                    EstiloBordes::TODOS.map(|b| (b, b.etiqueta())),
                    |p| p.apariencia.estilo_bordes,
                    |p, v| p.apariencia.estilo_bordes = v,
                )
                .description("Forma de las esquinas en botones y paneles."),
            abrir_carpeta("Temas personalizados", directorio.carpeta_themes())
                .description("Carpeta para archivos de tema .json."),
        ],
    );

    let tipografia = grupo(
        "Tipografía",
        &["Apariencia", "tipografia"],
        [
            campos
                .selector(
                    "Fuente de la interfaz",
                    opciones_fuente(&catalogo.fuentes_ui),
                    |p| p.apariencia.fuente_ui.clone(),
                    |p, v| p.apariencia.fuente_ui = v,
                )
                .description("Fuentes proporcionales para menús, botones y formularios."),
            campos
                .selector(
                    "Fuente monoespaciada",
                    opciones_fuente(&catalogo.fuentes_mono),
                    |p| p.apariencia.fuente_mono.clone(),
                    |p, v| p.apariencia.fuente_mono = v,
                )
                .description("Mantiene alineadas las columnas de importes."),
            campos.selector(
                "Tamaño de fuente",
                TamanoFuente::TODOS.map(|t| (t, t.etiqueta())),
                |p| p.apariencia.tamano_fuente,
                |p, v| p.apariencia.tamano_fuente = v,
            ),
            abrir_carpeta("Fuentes personalizadas", directorio.carpeta_fonts())
                .description("Carpeta para archivos de fuente .ttf y .otf."),
        ],
    );

    SettingPage::new("Apariencia")
        .icon(IconName::Palette)
        .default_open(true)
        .groups([interfaz, tipografia])
}
