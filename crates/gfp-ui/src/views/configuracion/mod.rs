mod apariencia;
mod bases_de_datos;
mod campos;
mod general;
mod geometria;
mod sesion;

use std::rc::Rc;

use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::setting::Settings;
use gpui_kit::component::Sizable;
use gpui_kit::*;

use crate::actualizador::ActualizadorApp;
use crate::apariencia::actualizar_catalogo;
use crate::components::dialogs::{ConfigVentanaModal, OpcionesVentanaModal, abrir_ventana_modal};
use crate::components::title_bar::altura_barra_titulo;
use crate::store::AppStore;

use campos::Campos;
use geometria::GeometriaConfiguracion;
use sesion::configuracion_visible;

#[derive(Default)]
struct VentanaConfiguracion(Option<AnyWindowHandle>);

impl Global for VentanaConfiguracion {}

pub fn abrir_dialog_configuracion(
    store: Entity<AppStore>,
    actualizador: Entity<ActualizadorApp>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(handle) = cx
        .try_global::<VentanaConfiguracion>()
        .and_then(|ventana| ventana.0)
        && handle
            .update(cx, |_, ventana, _| ventana.activate_window())
            .is_ok()
    {
        return;
    }

    let directorio = store.read(cx).directorio().clone();
    actualizar_catalogo(&directorio, cx);

    let geom_inicial = GeometriaConfiguracion::desde_ventana(window);
    let ancho = geom_inicial.ancho_dialogo;
    let alto = geom_inicial.alto_panel + altura_barra_titulo(window.rem_size());

    abrir_ventana_modal(
        window,
        ConfigVentanaModal {
            titulo: "Configuración".into(),
            tamano: size(ancho, alto),
            tamano_min: size(px(560.), px(380.)),
            al_abrir: Some(Box::new(|handle, cx| {
                cx.set_global(VentanaConfiguracion(Some(handle)));
            })),
        },
        move |modal_window, cx| {
            let inicial = configuracion_visible(store.read(cx).configuracion(), cx);
            let campos = Campos::new(inicial, store.clone());
            let paginas = [
                apariencia::pagina(&campos, &directorio, modal_window, cx),
                general::pagina(&campos, &directorio, actualizador, cx),
                bases_de_datos::pagina(store.clone(), modal_window, cx),
            ];
            let confirmadores = campos.confirmadores();

            let opciones = OpcionesVentanaModal {
                titulo: "Configuración".into(),
                cuerpo_sin_relleno: true,
                on_ok: None,
                on_close: Some(Rc::new(move |window, cx| {
                    confirmadores.confirmar_todos(window, cx);
                    cx.set_global(VentanaConfiguracion(None));
                })),
            };

            let cuerpo = Box::new(move |window: &mut Window, _cx: &mut App| {
                let geom = GeometriaConfiguracion::desde_ventana(window);
                Settings::new("cfg-ajustes")
                    .sidebar_width(geom.sidebar_ancho)
                    .sidebar_size_range(geom.sidebar_rango)
                    .with_group_variant(GroupBoxVariant::Outline)
                    .small()
                    .pages(paginas.clone())
                    .into_any_element()
            });

            (opciones, cuerpo, None)
        },
        cx,
    );
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_config::{Configuracion, EfectoFondo, EstiloBordes, OpacidadVentana};
    use gpui_kit::component::Root;
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{AppContext, Modifiers, TestAppContext, px, size};

    use super::abrir_dialog_configuracion;
    use crate::test_support::{abrir_contexto_modal, abrir_store_en_disco, dibujar};

    #[gpui_kit::test]
    fn dialogo_configuracion_aplica_cambios_al_instante_sin_confirmar_ni_cancelar(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let apariencia_inicial = store.read_with(cx, |s, _| s.configuracion().apariencia.clone());

        cx.update(gpui_kit::init);
        cx.update(|cx| crate::apariencia::inicializar(&dir, &apariencia_inicial, cx));
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1200.), px(900.)));

        let store_dialog = store.clone();
        padre.update(|window, cx| {
            let actualizador = cx.new(|_| crate::actualizador::ActualizadorApp::new(Vec::new()));
            abrir_dialog_configuracion(store_dialog, actualizador, window, cx);
        });
        let mut modal = abrir_contexto_modal(cx);
        modal.simulate_resize(size(px(912.), px(672.)));
        dibujar(&mut modal);

        assert_eq!(cx.windows().len(), 2);
        assert!(modal.debug_bounds("dialog-0").is_some());
        assert!(modal.debug_bounds("cfg-guardar").is_none());
        assert!(modal.debug_bounds("cfg-cancelar").is_none());

        let selector = modal
            .debug_bounds("cfg-sel-Estilo de bordes")
            .expect("Debe renderizar el selector de estilo de bordes");
        modal.simulate_click(selector.center(), Modifiers::default());
        dibujar(&mut modal);
        modal.simulate_keystrokes("down");
        dibujar(&mut modal);
        modal.simulate_keystrokes("enter");
        dibujar(&mut modal);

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
        assert_eq!(cx.windows().len(), 2);

        // Enter no debe cerrar la ventana cuando no hay acción de confirmación.
        modal.simulate_keystrokes("enter");
        dibujar(&mut modal);
        assert_eq!(cx.windows().len(), 2);

        // Escape cierra la ventana modal conservando el cambio ya aplicado y persistido.
        modal.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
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

    #[gpui_kit::test]
    fn efecto_desenfoque_muestra_indicacion_con_opacidad_total_y_se_oculta_al_bajarla(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let apariencia_inicial = store.read_with(cx, |s, _| s.configuracion().apariencia.clone());

        cx.update(gpui_kit::init);
        cx.update(|cx| crate::apariencia::inicializar(&dir, &apariencia_inicial, cx));
        let (_root, padre) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });
        padre.simulate_resize(size(px(1200.), px(900.)));

        let store_dialog = store.clone();
        padre.update(|window, cx| {
            let actualizador = cx.new(|_| crate::actualizador::ActualizadorApp::new(Vec::new()));
            abrir_dialog_configuracion(store_dialog, actualizador, window, cx);
        });
        let mut modal = abrir_contexto_modal(cx);
        modal.simulate_resize(size(px(912.), px(672.)));
        dibujar(&mut modal);

        assert!(modal.debug_bounds("cfg-opacidad-control").is_some());
        assert!(modal.debug_bounds("cfg-aviso-desenfoque-opaco").is_none());

        // Al activar «Desenfoque» estando al 100%, se conserva 100% y se muestra la indicación.
        let selector = modal
            .debug_bounds("cfg-sel-Efecto de fondo")
            .expect("Debe renderizar el selector de efecto de fondo");
        modal.simulate_click(selector.center(), Modifiers::default());
        dibujar(&mut modal);
        modal.simulate_keystrokes("down");
        dibujar(&mut modal);
        modal.simulate_keystrokes("down");
        dibujar(&mut modal);
        modal.simulate_keystrokes("enter");
        dibujar(&mut modal);

        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.efecto_fondo),
            EfectoFondo::Desenfoque
        );
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.opacidad),
            OpacidadVentana::nuevo(100)
        );
        assert!(modal.debug_bounds("cfg-aviso-desenfoque-opaco").is_some());

        // Al reducir la opacidad por debajo del 100%, la indicación desaparece y el fondo se vuelve translúcido.
        let store_op = store.clone();
        modal.update(|window, cx| {
            super::sesion::aplicar_preferencia_en_ventana(
                &store_op,
                |cfg| cfg.apariencia.opacidad = OpacidadVentana::nuevo(75),
                window,
                cx,
            );
        });
        dibujar(&mut modal);

        assert!(modal.debug_bounds("cfg-aviso-desenfoque-opaco").is_none());
        cx.read(|cx| {
            let bg = Theme::global(cx).colors.background;
            assert!(bg.a < 0.80 && bg.a > 0.70, "alpha inesperado: {}", bg.a);
        });
    }
}
