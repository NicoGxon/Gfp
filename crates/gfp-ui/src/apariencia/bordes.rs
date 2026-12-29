use gfp_config::EstiloBordes;
use gpui_kit::base::{Root, RootPlugin};
use gpui_kit::component::window_corner_radii;
use gpui_kit::{
    App, Context, Corners, Div, Empty, IntoElement, Pixels, Refineable, Render, Stateful,
    StyleRefinement, Styled, Window, px,
};

/// Grosor del marco exterior que dibuja `WindowBorder` en ventanas con decoraciones de cliente.
const GROSOR_BORDE_VENTANA: Pixels = px(1.0);

/// Métricas visuales de esquinas (componentes y ventana) derivadas de [`EstiloBordes`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RadiosBorde {
    pub radio: Pixels,
    pub radio_grande: Pixels,
    pub ventana: Pixels,
}

pub(crate) fn radios_bordes(estilo: EstiloBordes) -> RadiosBorde {
    let (radio, radio_grande, ventana) = match estilo {
        EstiloBordes::Cuadrado => (0.0, 0.0, 0.0),
        EstiloBordes::Sutil => (4.0, 6.0, 6.0),
        EstiloBordes::Estandar => (6.0, 8.0, 10.0),
        EstiloBordes::Redondeado => (12.0, 16.0, 14.0),
    };
    RadiosBorde {
        radio: px(radio),
        radio_grande: px(radio_grande),
        ventana: px(ventana),
    }
}

fn radios_internos_desde_ventana(externos: Corners<Pixels>) -> Corners<Pixels> {
    externos.map(|radio| (*radio - GROSOR_BORDE_VENTANA).max(px(0.0)))
}

/// Radios de esquina concéntricos para superficies situadas dentro del borde de 1 px de `WindowBorder`.
pub(crate) fn radios_internos_ventana(window: &Window, cx: &App) -> Corners<Pixels> {
    radios_internos_desde_ventana(window_corner_radii(window, cx))
}

/// Registra el plugin de `Root` que ajusta los radios internos de la superficie de ventana.
pub(super) fn registrar_esquinas_concentricas(cx: &mut App) {
    Root::register_plugin(cx, |_, _| EsquinasVentanaConcentricas);
}

/// Plugin de `Root` que sobrescribe los radios de la superficie interna con el radio concéntrico
/// (`window_radius - 1 px`) tras el plugin de `gpui-component`, evitando rendijas en esquinas redondeadas.
struct EsquinasVentanaConcentricas;

impl Render for EsquinasVentanaConcentricas {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl RootPlugin for EsquinasVentanaConcentricas {
    fn style(&self, surface: &mut Stateful<Div>, window: &mut Window, cx: &mut App) {
        let radios = radios_internos_ventana(window, cx);
        surface.style().refine(
            &StyleRefinement::default()
                .rounded_tl(radios.top_left)
                .rounded_tr(radios.top_right)
                .rounded_bl(radios.bottom_left)
                .rounded_br(radios.bottom_right),
        );
    }

    fn has_open_layers(&self, _cx: &App) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EsquinasVentanaConcentricas, radios_bordes, radios_internos_desde_ventana,
        registrar_esquinas_concentricas,
    };
    use gfp_config::EstiloBordes;
    use gpui_kit::base::{Root, RootPlugin};
    use gpui_kit::{AppContext, Corners, Empty, TestAppContext, px};

    #[test]
    fn radios_bordes_crecen_monotonicamente_y_respetan_tabla_por_estilo() {
        let mut ventana_anterior = px(-1.0);
        for estilo in EstiloBordes::TODOS {
            let radios = radios_bordes(estilo);
            assert!(radios.radio <= radios.radio_grande);
            assert!(radios.ventana > ventana_anterior);
            ventana_anterior = radios.ventana;
        }
        assert_eq!(radios_bordes(EstiloBordes::Cuadrado).ventana, px(0.0));
        assert_eq!(radios_bordes(EstiloBordes::Sutil).ventana, px(6.0));
        assert_eq!(radios_bordes(EstiloBordes::Estandar).ventana, px(10.0));
        assert_eq!(radios_bordes(EstiloBordes::Redondeado).ventana, px(14.0));
    }

    #[test]
    fn radios_internos_restan_el_grosor_del_borde_sin_bajar_de_cero() {
        assert_eq!(
            radios_internos_desde_ventana(Corners::all(px(0.0))),
            Corners::all(px(0.0))
        );
        assert_eq!(
            radios_internos_desde_ventana(Corners::all(px(14.0))),
            Corners::all(px(13.0))
        );
        assert_eq!(
            radios_internos_desde_ventana(Corners {
                top_left: px(0.0),
                top_right: px(10.0),
                bottom_right: px(0.5),
                bottom_left: px(6.0),
            }),
            Corners {
                top_left: px(0.0),
                top_right: px(9.0),
                bottom_right: px(0.0),
                bottom_left: px(5.0),
            }
        );
    }

    #[gpui_kit::test]
    fn registrar_esquinas_concentricas_monta_plugin_sin_capas_en_root(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            registrar_esquinas_concentricas(cx);
        });
        let (root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| Empty);
            Root::new(vista, window, cx)
        });

        root.read_with(cx, |root, cx| {
            let plugin = root
                .plugin::<EsquinasVentanaConcentricas>()
                .expect("debe montar el plugin de esquinas concéntricas en Root");
            assert!(!plugin.read(cx).has_open_layers(cx));
        });
    }
}
