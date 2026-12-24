mod apariencia;
mod bases_de_datos;
mod campos;
mod general;
mod geometria;
mod sesion;

use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::setting::Settings;
use gpui_kit::component::{ActiveTheme, Sizable, WindowExt};
use gpui_kit::*;

use crate::actualizador::ActualizadorApp;
use crate::apariencia::actualizar_catalogo;
use crate::store::AppStore;

use campos::Campos;
use geometria::GeometriaConfiguracion;
use sesion::configuracion_visible;

pub fn abrir_dialog_configuracion(
    store: Entity<AppStore>,
    actualizador: Entity<ActualizadorApp>,
    window: &mut Window,
    cx: &mut App,
) {
    let directorio = store.read(cx).directorio().clone();
    actualizar_catalogo(&directorio, cx);

    let inicial = configuracion_visible(store.read(cx).configuracion(), cx);
    let campos = Campos::new(inicial, store.clone());
    let paginas = [
        apariencia::pagina(&campos, &directorio, window, cx),
        general::pagina(&campos, &directorio, actualizador, cx),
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

        let confirmadores_close = confirmadores.clone();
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
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                confirmadores_close.confirmar_todos(window, cx);
            })
    });
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_config::{Configuracion, EstiloBordes};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::component::{Root, WindowExt};
    use gpui_kit::{AppContext, Modifiers, TestAppContext, px, size};

    use super::abrir_dialog_configuracion;
    use crate::test_support::{abrir_store_en_disco, dibujar};

    #[gpui_kit::test]
    fn dialogo_configuracion_aplica_cambios_al_instante_sin_confirmar_ni_cancelar(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let apariencia_inicial = store.read_with(cx, |s, _| s.configuracion().apariencia.clone());

        cx.update(gpui_kit::init);
        cx.update(|cx| crate::apariencia::inicializar(&dir, &apariencia_inicial, cx));
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        cx.simulate_resize(size(px(1200.), px(900.)));

        let store_dialog = store.clone();
        cx.update(|window, cx| {
            let actualizador = cx.new(|_| crate::actualizador::ActualizadorApp::new(Vec::new()));
            abrir_dialog_configuracion(store_dialog, actualizador, window, cx);
        });
        dibujar(cx);

        cx.update(|window, cx| assert!(window.has_active_dialog(cx)));
        assert!(cx.debug_bounds("dialog-0").is_some());
        assert!(cx.debug_bounds("cfg-guardar").is_none());
        assert!(cx.debug_bounds("cfg-cancelar").is_none());

        let selector = cx
            .debug_bounds("cfg-sel-Estilo de bordes")
            .expect("Debe renderizar el selector de estilo de bordes");
        cx.simulate_click(selector.center(), Modifiers::default());
        dibujar(cx);
        cx.simulate_keystrokes("down");
        dibujar(cx);
        cx.simulate_keystrokes("enter");
        dibujar(cx);

        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.estilo_bordes),
            EstiloBordes::Cuadrado
        );
        assert_eq!(
            Configuracion::cargar(&dir)
                .unwrap()
                .apariencia
                .estilo_bordes,
            EstiloBordes::Cuadrado
        );
        cx.read(|cx| assert_eq!(Theme::global(cx).radius, px(0.)));
        cx.update(|window, cx| assert!(window.has_active_dialog(cx)));

        // Enter no debe cerrar el diálogo cuando no hay acción de confirmación.
        cx.simulate_keystrokes("enter");
        dibujar(cx);
        cx.update(|window, cx| assert!(window.has_active_dialog(cx)));

        // Escape cierra el diálogo conservando el cambio ya aplicado y persistido.
        cx.simulate_keystrokes("escape");
        dibujar(cx);
        cx.update(|window, cx| assert!(!window.has_active_dialog(cx)));
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.estilo_bordes),
            EstiloBordes::Cuadrado
        );
        assert_eq!(
            Configuracion::cargar(&dir)
                .unwrap()
                .apariencia
                .estilo_bordes,
            EstiloBordes::Cuadrado
        );
        cx.read(|cx| assert_eq!(Theme::global(cx).radius, px(0.)));
    }
}
