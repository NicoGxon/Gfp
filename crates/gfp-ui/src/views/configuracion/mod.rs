mod apariencia;
mod bases_de_datos;
mod campos;
mod general;
mod geometria;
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
use geometria::GeometriaConfiguracion;
use sesion::SesionConfiguracion;

pub fn abrir_dialog_configuracion(store: Entity<AppStore>, window: &mut Window, cx: &mut App) {
    let directorio = store.read(cx).directorio().clone();
    actualizar_catalogo(&directorio, cx);

    let datos = store.read(cx);
    let mut inicial = datos.configuracion().clone();
    inicial.apariencia = cx
        .global::<CatalogoApariencia>()
        .resolver(&inicial.apariencia);
    let sesion = cx.new(|cx| SesionConfiguracion::con_store(inicial, &store, cx));
    let campos = Campos::new(sesion.read(cx).borrador().clone(), sesion.clone());
    let paginas = [
        apariencia::pagina(&campos, &directorio, window, cx),
        general::pagina(&campos, &directorio, store.clone(), cx),
        bases_de_datos::pagina(store.clone(), window, cx),
    ];
    let confirmadores = campos.confirmadores();

    window.open_dialog(cx, move |dialog, window, cx| {
        let geom = GeometriaConfiguracion::desde_ventana(window);

        let panel = Settings::new("cfg-ajustes")
            .sidebar_width(geom.sidebar_ancho)
            .sidebar_size_range(geom.sidebar_rango)
            .with_group_variant(GroupBoxVariant::Outline)
            .small()
            .pages(paginas.clone());

        let guardar = sesion.clone();
        let cerrar = sesion.clone();
        let confirmadores = confirmadores.clone();
        let store = store.clone();
        dialog
            .title("Configuración")
            .centered()
            .w(geom.ancho_dialogo)
            .child(
                div()
                    .w_full()
                    .h(geom.alto_panel)
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .overflow_hidden()
                    .child(panel),
            )
            .footer(pie(cx))
            .on_ok(move |_, window, cx| {
                confirmadores.confirmar_todos(window, cx);
                let resultado = guardar.update(cx, |s, cx| {
                    s.guardar(|apariencia, formato, registro| {
                        store.update(cx, |datos, cx| {
                            datos.guardar_preferencias(apariencia, formato, registro, cx)
                        })
                    })
                });
                match resultado {
                    Ok(()) => {
                        window.push_notification(
                            Notification::success("Preferencias guardadas."),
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
        .items_center()
        .gap_2()
        .child(
            Icon::new(IconName::Info)
                .size_4()
                .flex_shrink_0()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(
                    "La vista, la barra de inicio y el archivo de registros se aplican al volver a abrir GFP.",
                ),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap_2()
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
                ),
        )
}
