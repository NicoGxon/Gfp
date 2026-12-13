mod bases_de_datos;
mod campos;
mod paginas;
mod preferencias;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::setting::Settings;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, WindowExt, h_flex};
use gpui_kit::*;

use crate::store::AppStore;

use campos::Campos;
use preferencias::Preferencias;

pub fn abrir_dialog_configuracion(store: Entity<AppStore>, window: &mut Window, cx: &mut App) {
    let store = store.read(cx);
    let directorio = store.directorio().clone();
    let ruta_db = store.ruta_db().to_owned();
    let monedas = store
        .monedas()
        .iter()
        .map(|m| m.codigo.clone())
        .collect::<Vec<_>>();

    // Cada apertura tiene su propio borrador. El diálogo puede reconstruirse
    // al buscar o redimensionar sin volver a leer el disco ni perder elecciones.
    let preferencias = Preferencias::nuevas(cx.theme().is_dark(), &monedas);
    let campos = Campos::new(preferencias, cx);
    let paginas = [
        paginas::apariencia(&campos, directorio.carpeta_fonts()),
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
                            .child("Vista previa. Los cambios se descartan al cerrar."),
                    )
                    .child(
                        Button::new("cfg-cerrar")
                            .outline()
                            .label("Cerrar")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
    });
}
