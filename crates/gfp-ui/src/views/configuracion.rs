mod bases_de_datos;
mod campos;
mod paginas;
mod preferencias;

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::setting::Settings;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, WindowExt, h_flex};
use gpui_kit::*;

use crate::apariencia::{
    FUENTES_MONO_EMBEBIDAS, FUENTES_UI_EMBEBIDAS, aplicar_apariencia, cargar_catalogo_temas,
    registrar_fuentes_usuario,
};
use crate::store::AppStore;

use campos::Campos;
use preferencias::Preferencias;

pub fn abrir_dialog_configuracion(store: Entity<AppStore>, window: &mut Window, cx: &mut App) {
    let directorio = store.read(cx).directorio().clone();

    // Detecta fuentes .ttf/.otf nuevas añadidas por el usuario antes de abrir el panel.
    let nuevas_fuentes = registrar_fuentes_usuario(&directorio, cx);
    if !nuevas_fuentes.is_empty() {
        store.update(cx, |s, _| s.agregar_fuentes_usuario(nuevas_fuentes));
    }

    let (config, ruta_db, monedas, fuentes_usuario) = {
        let s = store.read(cx);
        (
            s.configuracion().clone(),
            s.ruta_db().to_owned(),
            s.monedas()
                .iter()
                .map(|m| m.codigo.clone())
                .collect::<Vec<_>>(),
            s.fuentes_usuario().to_vec(),
        )
    };

    let temas = Rc::new(cargar_catalogo_temas(&directorio, cx));

    let mut fuentes_ui: Vec<String> = FUENTES_UI_EMBEBIDAS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let mut fuentes_mono: Vec<String> = FUENTES_MONO_EMBEBIDAS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for f in &fuentes_usuario {
        if !fuentes_ui.contains(f) {
            fuentes_ui.push(f.clone());
        }
        if !fuentes_mono.contains(f) {
            fuentes_mono.push(f.clone());
        }
    }

    // Cada apertura tiene su propio borrador. El diálogo puede reconstruirse
    // al buscar o redimensionar sin volver a leer el disco ni perder elecciones.
    let preferencias = Preferencias::desde_config(&config, &monedas);
    let temas_preview = Rc::clone(&temas);
    let campos = Campos::new(
        preferencias,
        move |pref, cx| {
            aplicar_apariencia(&pref.a_apariencia(), &temas_preview, cx);
        },
        cx,
    );

    let apariencia_inicial = campos.inicial().a_apariencia();
    let borrador = campos.borrador();

    let paginas = [
        paginas::apariencia(
            &campos,
            &temas,
            &fuentes_ui,
            &fuentes_mono,
            directorio.carpeta_themes(),
            directorio.carpeta_fonts(),
        ),
        paginas::general(&campos, &monedas),
        bases_de_datos::pagina(&directorio, ruta_db, window, cx),
    ];

    window.open_dialog(cx, move |dialog, window, cx| {
        let alto = (window.viewport_size().height - px(160.)).clamp(px(180.), px(600.));
        let panel = Settings::new("cfg-ajustes")
            .sidebar_width(px(216.))
            .sidebar_size_range(px(176.)..px(300.))
            .with_group_variant(GroupBoxVariant::Outline)
            .small()
            .pages(paginas.clone());

        let temas_cancelar = Rc::clone(&temas);
        let temas_guardar = Rc::clone(&temas);
        let apariencia_restaurar = apariencia_inicial.clone();
        let borrador_guardar = borrador.clone();
        let store_guardar = store.clone();

        dialog
            .title("Configuración")
            .centered()
            .w(px(912.))
            .child(
                div()
                    .w_full()
                    .h(alto)
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .overflow_hidden()
                    .child(panel),
            )
            .footer(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Info)
                            .size_4()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Los cambios de apariencia se previsualizan al instante y se guardan en config.toml."),
                    )
                    .child(
                        Button::new("cfg-cancelar")
                            .outline()
                            .label("Cancelar")
                            .on_click(move |_, window, cx| {
                                aplicar_apariencia(&apariencia_restaurar, &temas_cancelar, cx);
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("cfg-guardar")
                            .primary()
                            .label("Guardar")
                            .on_click(move |_, window, cx| {
                                let apariencia = borrador_guardar.read(cx).a_apariencia();
                                let res = store_guardar.update(cx, |s, cx| {
                                    s.guardar_apariencia(apariencia.clone(), cx)
                                });
                                match res {
                                    Ok(()) => {
                                        aplicar_apariencia(&apariencia, &temas_guardar, cx);
                                        window.close_dialog(cx);
                                        window.push_notification(
                                            Notification::success(
                                                "Configuración de apariencia guardada.",
                                            ),
                                            cx,
                                        );
                                    }
                                    Err(err) => {
                                        window.push_notification(Notification::error(err), cx);
                                    }
                                }
                            }),
                    ),
            )
    });
}
