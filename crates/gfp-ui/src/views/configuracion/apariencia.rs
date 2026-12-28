use gfp_config::{DirectorioApp, EfectoFondo, EstiloBordes, OpacidadVentana, TamanoFuente};
use gpui_kit::assets::IconName;
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Icon, h_flex};
use gpui_kit::*;

use crate::apariencia::{CatalogoApariencia, TemaDisponible};

use super::campos::{Campos, abrir_carpeta, grupo};
use super::controles::{ControlOpacidad, ControlTamanoFuente};
use super::sesion::aplicar_preferencia_en_ventana;

fn agrupar_temas(temas: &[TemaDisponible]) -> Vec<(&'static str, Vec<(String, String)>)> {
    let mut oscuros = Vec::new();
    let mut claros = Vec::new();
    let mut personalizados = Vec::new();

    for tema in temas {
        if tema.es_usuario {
            personalizados.push((tema.nombre.clone(), format!("{} (usuario)", tema.nombre)));
        } else if tema.es_oscuro() {
            oscuros.push((tema.nombre.clone(), tema.nombre.clone()));
        } else {
            claros.push((tema.nombre.clone(), tema.nombre.clone()));
        }
    }

    [
        ("Oscuros", oscuros),
        ("Claros", claros),
        ("Personalizados", personalizados),
    ]
    .into_iter()
    .filter(|(_, opciones)| !opciones.is_empty())
    .collect()
}

pub(super) fn pagina(
    campos: &Campos,
    directorio: &DirectorioApp,
    window: &mut Window,
    cx: &mut App,
) -> SettingPage {
    let (grupos_temas, fuentes_ui, fuentes_mono) = {
        let catalogo = cx.global::<CatalogoApariencia>();
        (
            agrupar_temas(&catalogo.temas),
            catalogo.fuentes_ui.clone(),
            catalogo.fuentes_mono.clone(),
        )
    };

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
                .selector_agrupado(
                    "Tema de color",
                    grupos_temas,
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
                .description("Forma de las esquinas en ventanas, botones y paneles."),
            abrir_carpeta("Temas personalizados", directorio.carpeta_themes())
                .description("Carpeta para archivos de tema .json."),
        ],
    );

    let control_opacidad = cx.new(|cx| ControlOpacidad::new(campos.store.clone(), window, cx));
    let store_aviso = campos.store.clone();
    let control_opacidad_aviso = control_opacidad.clone();
    let transparencia = grupo(
        "Transparencia",
        &["Apariencia", "transparencia", "ventana", "cristal"],
        [
            campo_opacidad(campos, control_opacidad),
            campos
                .selector_con_palabras(
                    "Efecto de fondo",
                    EfectoFondo::TODOS.map(|e| (e, e.etiqueta())),
                    &[
                        "blur",
                        "desenfoque",
                        "efecto",
                        "fondo",
                        "cristal",
                        "transparencia",
                    ],
                    |p| p.apariencia.efecto_fondo,
                    |p, v| p.apariencia.efecto_fondo = v,
                )
                .description(
                    "Difumina el contenido detrás de la ventana cuando la opacidad es menor al 100%. Requiere soporte del compositor.",
                ),
        ],
    )
    .footer(move |_, cx| {
        let efecto = store_aviso.read(cx).configuracion().apariencia.efecto_fondo;
        let opacidad = control_opacidad_aviso.read(cx).valor_visible();
        if efecto == EfectoFondo::Desenfoque && opacidad.es_opaca() {
            h_flex()
                .debug_selector(|| "cfg-aviso-desenfoque-opaco".into())
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(cx.theme().warning)
                .child(Icon::new(IconName::Info).size(px(14.)).flex_shrink_0())
                .child(
                    "El desenfoque de fondo solo es visible cuando la opacidad es menor al 100%.",
                )
                .into_any_element()
        } else {
            Empty.into_any_element()
        }
    });

    let tipografia = grupo(
        "Tipografía",
        &["Apariencia", "tipografia"],
        [
            campos
                .selector_con_palabras(
                    "Fuente de la interfaz",
                    opciones_fuente(&fuentes_ui),
                    &["fuente", "interfaz", "texto", "sistema"],
                    |p| p.apariencia.fuente_ui.clone(),
                    |p, v| p.apariencia.fuente_ui = v,
                )
                .description(
                    "Familias proporcionales del sistema para menús, botones y formularios.",
                ),
            campos
                .selector_con_palabras(
                    "Fuente monoespaciada",
                    opciones_fuente(&fuentes_mono),
                    &["fuente", "monoespaciada", "importes", "sistema"],
                    |p| p.apariencia.fuente_mono.clone(),
                    |p, v| p.apariencia.fuente_mono = v,
                )
                .description(
                    "Familias monoespaciadas del sistema para alinear las columnas de importes.",
                ),
            campo_tamano_fuente(campos, window, cx),
        ],
    );

    SettingPage::new("Apariencia")
        .icon(IconName::Palette)
        .default_open(true)
        .groups([interfaz, transparencia, tipografia])
}

fn campo_opacidad(campos: &Campos, control: Entity<ControlOpacidad>) -> SettingItem {
    let inicial = campos.inicial.apariencia.opacidad;
    let store_dirty = campos.store.clone();
    let control_dirty = control.clone();
    let control_reset = control.clone();

    let control_confirmar = control.downgrade();
    campos.al_confirmar(move |window, cx| {
        let _ = control_confirmar.update(cx, |this, cx| this.confirmar_pendiente(window, cx));
    });

    SettingItem::new(
        "Opacidad de la ventana",
        SettingField::render(move |_, _, _| control.clone()).on_reset(
            move |cx| {
                store_dirty.read(cx).configuracion().apariencia.opacidad != inicial
                    || control_dirty.read(cx).valor_visible() != inicial
            },
            move |window, cx| {
                control_reset.update(cx, |this, cx| this.restablecer(inicial, window, cx));
            },
        ),
    )
    .description(format!(
        "Transparencia del fondo de la ventana ({}% a {}%). Al {}% la ventana es sólida.",
        OpacidadVentana::MIN,
        OpacidadVentana::MAX,
        OpacidadVentana::MAX
    ))
    .keywords([
        "opacidad",
        "transparencia",
        "alfa",
        "ventana",
        "fondo",
        "cristal",
    ])
}

fn campo_tamano_fuente(campos: &Campos, window: &mut Window, cx: &mut App) -> SettingItem {
    let inicial = campos.inicial.apariencia.tamano_fuente;
    let store_dirty = campos.store.clone();
    let store_reset = campos.store.clone();
    let control = cx.new(|cx| ControlTamanoFuente::new(campos.store.clone(), window, cx));

    let control_confirmar = control.downgrade();
    campos.al_confirmar(move |window, cx| {
        let _ = control_confirmar.update(cx, |this, cx| this.confirmar_entrada(window, cx));
    });

    SettingItem::new(
        "Tamaño de fuente",
        SettingField::render(move |_, _, _| control.clone()).on_reset(
            move |cx| store_dirty.read(cx).configuracion().apariencia.tamano_fuente != inicial,
            move |window, cx| {
                aplicar_preferencia_en_ventana(
                    &store_reset,
                    |cfg| cfg.apariencia.tamano_fuente = inicial,
                    window,
                    cx,
                );
            },
        ),
    )
    .description(format!(
        "Tamaño base del texto en píxeles ({} a {} px).",
        TamanoFuente::MIN,
        TamanoFuente::MAX
    ))
    .keywords(["tamano", "tamaño", "fuente", "texto", "zoom", "px"])
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::component::theme::{ThemeConfig, ThemeMode};

    use super::agrupar_temas;
    use crate::apariencia::TemaDisponible;

    fn tema_prueba(nombre: &str, mode: ThemeMode, es_usuario: bool) -> TemaDisponible {
        let mut config = ThemeConfig::default();
        config.name = nombre.to_string().into();
        config.mode = mode;
        TemaDisponible {
            nombre: nombre.to_string(),
            es_usuario,
            config: Rc::new(config),
        }
    }

    #[test]
    fn agrupa_temas_por_modo_y_personalizados() {
        let temas = vec![
            tema_prueba("Light", ThemeMode::Light, false),
            tema_prueba("Dark", ThemeMode::Dark, false),
            tema_prueba("Catppuccin Mocha", ThemeMode::Dark, false),
            tema_prueba("Catppuccin Latte", ThemeMode::Light, false),
        ];

        let grupos = agrupar_temas(&temas);
        assert_eq!(grupos.len(), 2);
        assert_eq!(grupos[0].0, "Oscuros");
        assert_eq!(
            grupos[0].1,
            vec![
                ("Dark".into(), "Dark".into()),
                ("Catppuccin Mocha".into(), "Catppuccin Mocha".into()),
            ]
        );
        assert_eq!(grupos[1].0, "Claros");
        assert_eq!(
            grupos[1].1,
            vec![
                ("Light".into(), "Light".into()),
                ("Catppuccin Latte".into(), "Catppuccin Latte".into()),
            ]
        );

        let mut con_usuario = temas;
        con_usuario.push(tema_prueba("Mi Tema", ThemeMode::Dark, true));
        let grupos = agrupar_temas(&con_usuario);
        assert_eq!(grupos.len(), 3);
        assert_eq!(grupos[2].0, "Personalizados");
        assert_eq!(
            grupos[2].1,
            vec![("Mi Tema".into(), "Mi Tema (usuario)".into())]
        );
    }
}
