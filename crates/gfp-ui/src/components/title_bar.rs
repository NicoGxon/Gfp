use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, Placement, Sizable, Size, StyledExt, TitleBar, h_flex,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::VERSION_APP;
use crate::apariencia::{es_ventana_translucida, radios_internos_ventana};
use crate::components::ButtonEtiquetaExt;
use crate::components::escala::{acotar_seguro, rem_seguro};

const LOGO_GFP_SVG: &[u8] =
    include_bytes!("../../../../assets/logos/gfp-firma-verde-marfil-simbolo.svg");
const ETIQUETA_VERSION: &str = "Versión:";

const ALTURA_MIN_PX: f32 = 36.0;
const ALTURA_MAX_PX: f32 = 46.0;
const TAMANO_BOTON_PX: f32 = 26.0;
const TAMANO_ICONO_BOTON_PX: f32 = 14.0;
const ANCHO_COMPACTO_ACTUALIZACION_PX: f32 = 640.0;

type CallbackActualizacion = Rc<dyn Fn(&mut Window, &mut App)>;

/// Estado visual y acción del botón condicional de actualización en la barra de título.
#[derive(Clone)]
pub struct BotonActualizacion {
    pub tag: SharedString,
    pub actualizando: bool,
    on_click: CallbackActualizacion,
}

impl BotonActualizacion {
    pub fn new(
        tag: impl Into<SharedString>,
        actualizando: bool,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            tag: tag.into(),
            actualizando,
            on_click: Rc::new(on_click),
        }
    }
}

/// Calcula la altura de la barra de título escalando con `rem` dentro de límites seguros
/// para evitar recortes con fuentes grandes.
pub(crate) fn altura_barra_titulo(rem: Pixels) -> Pixels {
    acotar_seguro(
        rems(2.25).to_pixels(rem_seguro(rem)),
        px(ALTURA_MIN_PX),
        px(ALTURA_MAX_PX),
    )
}

/// Construye el título de ventana del sistema operativo con el formato `GFP · <nombre_db>`.
pub fn titulo_ventana(nombre_db: &str) -> String {
    let limpio = nombre_db.trim();
    if limpio.is_empty() {
        "GFP".to_owned()
    } else {
        format!("GFP · {limpio}")
    }
}

/// Construye las opciones comunes de ventana de GFP (`app_id`, barra de título y fondo).
pub(crate) fn opciones_ventana_base(
    titulo: impl Into<SharedString>,
    fondo: WindowBackgroundAppearance,
) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(titulo.into()),
            ..TitleBar::title_bar_options()
        }),
        window_background: fondo,
        app_id: Some("gfp".into()),
        ..TitleBar::window_options()
    }
}

fn barra_titulo_base(window: &Window, cx: &App) -> TitleBar {
    let theme = cx.theme();
    let radios = radios_internos_ventana(window, cx);
    // En ventanas translúcidas evitamos el degradado por defecto de `TitleBar`, que mezcla
    // `title_bar` y `background` en RGBA no premultiplicado y puede invertir o agrisar el borde superior.
    TitleBar::new()
        .window_controls(false)
        .w_full()
        .rounded_tl(radios.top_left)
        .rounded_tr(radios.top_right)
        .when(es_ventana_translucida(cx), |el| el.bg(theme.title_bar))
}

fn variante_boton_cerrar(cx: &App) -> ButtonCustomVariant {
    let theme = cx.theme();
    ButtonCustomVariant::new(cx)
        .color(theme.transparent)
        .foreground(theme.secondary_foreground)
        .hover(theme.danger)
        .hover_foreground(theme.danger_foreground)
        .active(theme.danger_active)
}

/// Barra de título para ventanas modales, coherente con las convenciones de plataforma de `GfpTitleBar`.
pub(crate) fn barra_titulo_modal(
    titulo: SharedString,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let altura = altura_barra_titulo(window.rem_size());
    let mostrar_controles = mostrar_controles_ventana(window);
    let cierre_izquierda = cfg!(target_os = "linux")
        && layout_controles(cx)
            .left
            .into_iter()
            .flatten()
            .any(|boton| matches!(boton, WindowButton::Close));

    #[cfg(target_os = "windows")]
    let _ = &on_close;

    let boton_cerrar = mostrar_controles.then(|| {
        let base = Button::new("dialog-cerrar")
            .debug_selector(|| "dialog-cerrar".into())
            .size(px(TAMANO_BOTON_PX))
            .p_0()
            .tooltip("Cerrar")
            .tooltip_placement(Placement::Bottom)
            .accessibility_label("Cerrar")
            .custom(variante_boton_cerrar(cx))
            .child(Icon::new(IconName::WindowClose).size(px(TAMANO_ICONO_BOTON_PX)));

        #[cfg(target_os = "windows")]
        let base = base.window_control_area(WindowControlArea::Close);

        #[cfg(not(target_os = "windows"))]
        let base = base.on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_close(window, cx);
        });

        base
    });

    let (boton_izq, boton_der) = if cierre_izquierda {
        (boton_cerrar, None)
    } else {
        (None, boton_cerrar)
    };

    barra_titulo_base(window, cx)
        .h(altura)
        .px_4()
        .child(
            h_flex()
                .w_full()
                .h_full()
                .items_center()
                .justify_between()
                .gap_2()
                .when_some(boton_izq, |el, btn| el.child(btn))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child(titulo),
                )
                .when_some(boton_der, |el, btn| el.child(btn)),
        )
}

/// Barra de título de GFP con logo y versión a la izquierda, nombre de la base de datos centrado
/// y controles de ventana alineados a la guía de diseño (radio del tema, colores semánticos, tooltips y foco).
#[derive(IntoElement)]
pub struct GfpTitleBar {
    nombre_db: SharedString,
    ruta_db: SharedString,
    actualizacion: Option<BotonActualizacion>,
}

impl GfpTitleBar {
    pub fn new(nombre_db: impl Into<SharedString>, ruta_db: impl Into<SharedString>) -> Self {
        Self {
            nombre_db: nombre_db.into(),
            ruta_db: ruta_db.into(),
            actualizacion: None,
        }
    }

    pub fn actualizacion(mut self, boton: Option<BotonActualizacion>) -> Self {
        self.actualizacion = boton;
        self
    }
}

fn layout_controles(_cx: &App) -> WindowButtonLayout {
    #[cfg(target_os = "linux")]
    {
        _cx.button_layout()
            .unwrap_or_else(WindowButtonLayout::linux_default)
    }

    #[cfg(not(target_os = "linux"))]
    {
        WindowButtonLayout {
            left: [None; MAX_BUTTONS_PER_SIDE],
            right: [
                Some(WindowButton::Minimize),
                Some(WindowButton::Maximize),
                Some(WindowButton::Close),
            ],
        }
    }
}

fn botones_soportados(
    botones: [Option<WindowButton>; MAX_BUTTONS_PER_SIDE],
    soportados: WindowControls,
) -> Vec<WindowButton> {
    botones
        .into_iter()
        .flatten()
        .filter(|boton| match boton {
            WindowButton::Minimize => soportados.minimize,
            WindowButton::Maximize => soportados.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

fn mostrar_controles_ventana(window: &Window) -> bool {
    if cfg!(target_os = "macos") || cfg!(target_family = "wasm") {
        return false;
    }

    #[cfg(target_os = "linux")]
    {
        matches!(window.window_decorations(), Decorations::Client { .. })
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        true
    }
}

fn render_boton_ventana(boton: WindowButton, maximizada: bool, cx: &App) -> impl IntoElement {
    let (id, icono, etiqueta, area) = match boton {
        WindowButton::Minimize => (
            "title-bar-minimize",
            IconName::WindowMinimize,
            "Minimizar",
            WindowControlArea::Min,
        ),
        WindowButton::Maximize if maximizada => (
            "title-bar-restore",
            IconName::WindowRestore,
            "Restaurar",
            WindowControlArea::Max,
        ),
        WindowButton::Maximize => (
            "title-bar-maximize",
            IconName::WindowMaximize,
            "Maximizar",
            WindowControlArea::Max,
        ),
        WindowButton::Close => (
            "title-bar-close",
            IconName::WindowClose,
            "Cerrar",
            WindowControlArea::Close,
        ),
    };

    #[cfg(not(target_os = "windows"))]
    let _ = area;

    let base = Button::new(id)
        .debug_selector(move || id.into())
        .size(px(TAMANO_BOTON_PX))
        .p_0()
        .tooltip(etiqueta)
        .tooltip_placement(Placement::Bottom)
        .accessibility_label(etiqueta)
        .child(Icon::new(icono).size(px(TAMANO_ICONO_BOTON_PX)));

    let estilizado = if matches!(boton, WindowButton::Close) {
        base.custom(variante_boton_cerrar(cx))
    } else {
        base.ghost()
    };

    estilizado
        .when(cfg!(target_os = "windows"), |el| {
            #[cfg(target_os = "windows")]
            {
                el.window_control_area(area)
            }
            #[cfg(not(target_os = "windows"))]
            {
                el
            }
        })
        .when(cfg!(target_os = "linux"), |el| {
            #[cfg(target_os = "linux")]
            {
                el.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    match boton {
                        WindowButton::Minimize => window.minimize_window(),
                        WindowButton::Maximize => window.zoom_window(),
                        WindowButton::Close => window.remove_window(),
                    }
                })
            }
            #[cfg(not(target_os = "linux"))]
            {
                el
            }
        })
}

fn render_boton_actualizacion(
    boton: BotonActualizacion,
    compacto: bool,
) -> impl IntoElement {
    let tooltip = if boton.actualizando {
        format!("Descargando e instalando {}...", boton.tag)
    } else {
        format!(
            "Actualizar de v{VERSION_APP} a {} y reiniciar",
            boton.tag
        )
    };
    let texto = if boton.actualizando {
        "Actualizando...".to_owned()
    } else {
        format!("Actualizar a {}", boton.tag)
    };
    let icono = if boton.actualizando {
        IconName::RefreshCw
    } else {
        IconName::Download
    };
    let on_click = boton.on_click;

    let base = Button::new("title-bar-update-btn")
        .debug_selector(|| "title-bar-update-btn".into())
        .primary()
        .xsmall()
        .flex_shrink_0()
        .disabled(boton.actualizando)
        .tooltip(tooltip.clone())
        .tooltip_placement(Placement::Bottom)
        .accessibility_label(tooltip)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        });

    if compacto {
        base.size(px(TAMANO_BOTON_PX))
            .p_0()
            .child(Icon::new(icono).size(px(TAMANO_ICONO_BOTON_PX)))
    } else {
        base.h(px(TAMANO_BOTON_PX))
            .icon(Icon::new(icono).size(px(TAMANO_ICONO_BOTON_PX)))
            .etiqueta_con_tamano(texto, Size::XSmall)
    }
}

impl RenderOnce for GfpTitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let altura = altura_barra_titulo(window.rem_size());
        let mostrar_controles = mostrar_controles_ventana(window);
        let layout = layout_controles(cx);
        let soportados = window.window_controls();
        let maximizada = window.is_maximized();
        let controles_izq = if mostrar_controles && cfg!(target_os = "linux") {
            botones_soportados(layout.left, soportados)
        } else {
            Vec::new()
        };
        let controles_der = if mostrar_controles {
            botones_soportados(layout.right, soportados)
        } else {
            Vec::new()
        };
        let ruta_tooltip = self.ruta_db;

        let zona_izquierda = h_flex()
            .flex_1()
            .items_center()
            .gap_2()
            .when(!controles_izq.is_empty(), |el| {
                el.child(
                    h_flex()
                        .id("gfp-window-controls-left")
                        .flex_shrink_0()
                        .items_center()
                        .gap_1()
                        .children(
                            controles_izq
                                .into_iter()
                                .map(|boton| render_boton_ventana(boton, maximizada, cx)),
                        ),
                )
            })
            .child(
                h_flex()
                    .debug_selector(|| "gfp-logo".into())
                    .size(px(22.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius)
                    .bg(theme.primary)
                    .child(
                        Icon::default()
                            .data(LOGO_GFP_SVG)
                            .size(px(18.))
                            .text_color(theme.primary_foreground),
                    ),
            )
            .child(
                h_flex()
                    .id("title-bar-app-version")
                    .debug_selector(|| "title-bar-app-version".into())
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(div().font_bold().child(ETIQUETA_VERSION))
                    .child(div().font_normal().child(VERSION_APP)),
            );

        let zona_centro = div().w_1_2().min_w_0().h_full().relative().child(
            h_flex()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("title-bar-db-name")
                        .debug_selector(|| "title-bar-db-name".into())
                        .max_w_full()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_bold()
                        .text_color(theme.muted_foreground)
                        .child(self.nombre_db)
                        .tooltip(move |window, cx| {
                            Tooltip::new(ruta_tooltip.clone()).build(window, cx)
                        }),
                ),
        );

        let compacto_actualizacion =
            window.viewport_size().width < px(ANCHO_COMPACTO_ACTUALIZACION_PX);
        let zona_derecha = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap_2()
            .when_some(self.actualizacion, |el, boton| {
                el.child(render_boton_actualizacion(boton, compacto_actualizacion))
            })
            .when(!controles_der.is_empty(), |el| {
                el.child(
                    h_flex()
                        .id("gfp-window-controls-right")
                        .flex_shrink_0()
                        .items_center()
                        .gap_1()
                        .children(
                            controles_der
                                .into_iter()
                                .map(|boton| render_boton_ventana(boton, maximizada, cx)),
                        ),
                )
            });

        barra_titulo_base(window, cx)
            .overflow_hidden()
            .h(altura)
            .pr_2()
            .child(
                h_flex()
                    .h_full()
                    .w_full()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .items_center()
                    .gap_2()
                    .child(zona_izquierda)
                    .child(zona_centro)
                    .child(zona_derecha),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{altura_barra_titulo, botones_soportados, titulo_ventana};
    use gpui_kit::{px, WindowButton, WindowButtonLayout, WindowControls};

    #[cfg(debug_assertions)]
    struct VistaTitleBar {
        nombre_db: &'static str,
        tag_actualizacion: Option<&'static str>,
    }

    #[cfg(debug_assertions)]
    impl gpui_kit::Render for VistaTitleBar {
        fn render(
            &mut self,
            _window: &mut gpui_kit::Window,
            _cx: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            use gpui_kit::{div, ParentElement, Styled};

            let boton = self
                .tag_actualizacion
                .map(|tag| super::BotonActualizacion::new(tag, false, |_, _| {}));
            div().size_full().child(
                super::GfpTitleBar::new(self.nombre_db, "/tmp/databases/principal.db")
                    .actualizacion(boton),
            )
        }
    }

    #[test]
    fn altura_barra_titulo_escala_y_se_acota_para_fuentes_extremas() {
        assert_eq!(altura_barra_titulo(px(10.)), px(36.));
        assert_eq!(altura_barra_titulo(px(16.)), px(36.));
        assert_eq!(altura_barra_titulo(px(28.)), px(46.));
        assert_eq!(altura_barra_titulo(px(32.)), px(46.));
    }

    #[test]
    fn titulo_ventana_formatea_nombre_y_respaldo_vacio() {
        assert_eq!(titulo_ventana("principal"), "GFP · principal");
        assert_eq!(titulo_ventana("  negocio  "), "GFP · negocio");
        assert_eq!(titulo_ventana("   "), "GFP");
        assert_eq!(titulo_ventana(""), "GFP");
    }

    #[test]
    fn botones_soportados_respeta_orden_y_capacidades_del_gestor() {
        let layout = WindowButtonLayout {
            left: [
                Some(WindowButton::Close),
                Some(WindowButton::Minimize),
                None,
            ],
            right: [
                Some(WindowButton::Maximize),
                Some(WindowButton::Minimize),
                Some(WindowButton::Close),
            ],
        };
        let solo_cerrar = WindowControls {
            fullscreen: false,
            maximize: false,
            minimize: false,
            window_menu: false,
        };
        let sin_maximizar = WindowControls {
            fullscreen: true,
            maximize: false,
            minimize: true,
            window_menu: true,
        };

        assert_eq!(
            botones_soportados(layout.left, sin_maximizar),
            vec![WindowButton::Close, WindowButton::Minimize]
        );
        assert_eq!(
            botones_soportados(layout.right, sin_maximizar),
            vec![WindowButton::Minimize, WindowButton::Close]
        );
        assert_eq!(
            botones_soportados(layout.right, solo_cerrar),
            vec![WindowButton::Close]
        );
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn renderiza_logo_version_y_nombre_de_base_centrado(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::size;
        cx.update(gpui_kit::init);
        let (_vista, cx) = cx.add_window_view(|_, _| VistaTitleBar {
            nombre_db: "principal",
            tag_actualizacion: None,
        });
        cx.simulate_resize(size(px(800.), px(200.)));
        crate::test_support::dibujar(cx);

        assert!(cx.debug_bounds("title-bar-update-btn").is_none());

        let altura = altura_barra_titulo(px(16.));
        let logo = cx
            .debug_bounds("gfp-logo")
            .expect("debe renderizar el logo en la barra de título");
        let version = cx
            .debug_bounds("title-bar-app-version")
            .expect("debe renderizar la versión junto al logo");
        let nombre_db = cx
            .debug_bounds("title-bar-db-name")
            .expect("debe renderizar el nombre de la base de datos");

        assert!(logo.size.width > px(0.) && logo.size.height > px(0.));
        assert!(logo.bottom() <= altura);
        assert!(version.size.width > px(0.) && version.size.height > px(0.));
        assert!(version.bottom() <= altura);
        assert!(logo.right() <= version.left());
        assert!(nombre_db.size.width > px(0.) && nombre_db.size.height > px(0.));
        assert!(nombre_db.bottom() <= altura);
        assert!(version.right() < nombre_db.left());
        assert!((f32::from(nombre_db.center().x) - 400.0).abs() < 24.0);
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn nombre_largo_trunca_sin_solapar_version_en_ventana_estrecha(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::size;
        cx.update(gpui_kit::init);
        let (_vista, cx) = cx.add_window_view(|_, _| VistaTitleBar {
            nombre_db: "base-de-datos-con-un-nombre-extremadamente-largo-para-probar-truncado",
            tag_actualizacion: None,
        });
        cx.simulate_resize(size(px(360.), px(200.)));
        crate::test_support::dibujar(cx);

        let version = cx
            .debug_bounds("title-bar-app-version")
            .expect("debe renderizar la versión");
        let nombre_db = cx
            .debug_bounds("title-bar-db-name")
            .expect("debe renderizar el nombre de la base de datos");

        assert!(
            version.right() <= nombre_db.left(),
            "version={version:?}, nombre_db={nombre_db:?}"
        );
        assert!(
            nombre_db.right() <= px(360.),
            "version={version:?}, nombre_db={nombre_db:?}"
        );
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn boton_actualizacion_aparece_con_nueva_version_y_se_adapta_a_ventana_estrecha(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::size;
        cx.update(gpui_kit::init);
        let (_vista, cx) = cx.add_window_view(|_, _| VistaTitleBar {
            nombre_db: "principal",
            tag_actualizacion: Some("v0.2.0"),
        });

        let altura = altura_barra_titulo(px(16.));
        cx.simulate_resize(size(px(1120.), px(200.)));
        crate::test_support::dibujar(cx);

        let nombre_db = cx.debug_bounds("title-bar-db-name").unwrap();
        let boton_amplio = cx
            .debug_bounds("title-bar-update-btn")
            .expect("debe renderizar el botón de actualización");
        assert!(boton_amplio.bottom() <= altura);
        assert!(nombre_db.right() <= boton_amplio.left());
        assert!(boton_amplio.right() <= px(1120.));

        // En ventana estrecha cambia a modo compacto (solo icono) sin solapar el título.
        cx.simulate_resize(size(px(360.), px(200.)));
        crate::test_support::dibujar(cx);
        let nombre_estrecho = cx.debug_bounds("title-bar-db-name").unwrap();
        let boton_compacto = cx
            .debug_bounds("title-bar-update-btn")
            .expect("debe mantenerse visible en modo compacto");
        assert!(boton_compacto.size.width < boton_amplio.size.width);
        assert!(nombre_estrecho.right() <= boton_compacto.left());
        assert!(boton_compacto.right() <= px(360.));
    }
}
