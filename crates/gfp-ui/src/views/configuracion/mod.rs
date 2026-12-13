mod apariencia;
mod bases_de_datos;
mod campos;
mod general;
mod sesion;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::{Cancel, Confirm};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::setting::Settings;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, WindowExt, h_flex};
use gpui_kit::*;

use crate::apariencia::{CatalogoApariencia, actualizar_catalogo, instalar_tema};
use crate::store::AppStore;

use campos::Campos;
use sesion::SesionConfiguracion;

pub fn abrir_dialog_configuracion(store: Entity<AppStore>, window: &mut Window, cx: &mut App) {
    let directorio = store.read(cx).directorio().clone();
    actualizar_catalogo(&directorio, cx);

    let datos = store.read(cx);
    let ruta_db = datos.ruta_db().to_owned();
    let monedas: Vec<_> = datos.monedas().iter().map(|m| m.codigo.clone()).collect();
    let mut inicial = datos.configuracion().clone();
    inicial.apariencia = cx
        .global::<CatalogoApariencia>()
        .resolver(&inicial.apariencia);
    let sesion = cx.new(|_| SesionConfiguracion::new(inicial, &monedas));
    let campos = Campos {
        inicial: sesion.read(cx).borrador().clone(),
        sesion: sesion.clone(),
    };
    let paginas = [
        apariencia::pagina(&campos, cx.global::<CatalogoApariencia>(), &directorio),
        general::pagina(&campos, &monedas),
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

        let guardar = sesion.clone();
        let cerrar = sesion.clone();
        let store = store.clone();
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
            .footer(pie(cx))
            .on_ok(move |_, window, cx| {
                let resultado = guardar.update(cx, |s, cx| {
                    s.guardar(|apariencia, numero| {
                        store.update(cx, |datos, cx| {
                            datos.guardar_interfaz(apariencia, numero, cx)
                        })
                    })
                });
                match resultado {
                    Ok(()) => {
                        window.push_notification(
                            Notification::success("Preferencias de interfaz guardadas."),
                            cx,
                        );
                        true
                    }
                    Err(error) => {
                        window.push_notification(Notification::error(error), cx);
                        false
                    }
                }
            })
            .on_close(move |_, _, cx| {
                if let Some(tema) = cerrar.update(cx, |s, _| s.cerrar()) {
                    instalar_tema(tema, cx);
                }
            })
    });
}

/// Los botones usan las mismas acciones que el teclado y los cierres nativos.
fn pie(cx: &App) -> impl IntoElement + use<> {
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
                .child("Se guardan la apariencia, el formato numérico y el estado inicial de la barra."),
        )
        .child(
            Button::new("cfg-cancelar")
                .outline()
                .label("Cancelar")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(Cancel), cx)),
        )
        .child(
            Button::new("cfg-guardar")
                .primary()
                .label("Guardar")
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(Confirm { secondary: false }), cx)
                }),
        )
}
