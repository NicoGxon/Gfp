mod bordes;
mod catalogo;
mod fuentes;
mod temas;
mod transparencia;

use std::rc::Rc;

use gfp_config::{AparienciaConfig, DirectorioApp, EfectoFondo};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    App, BorrowAppContext, Global, Pixels, SharedString, Window, WindowBackgroundAppearance, px,
};

pub(crate) use bordes::{radios_bordes, radios_internos_ventana};
pub(crate) use catalogo::CatalogoApariencia;
#[cfg(test)]
pub(crate) use fuentes::desplazamiento_optico_px;
pub(crate) use temas::TemaDisponible;
#[cfg(test)]
pub(crate) use transparencia::tests::fondo_ventana_tema;

struct AjusteOpticoFuenteUi {
    familia: SharedString,
    desplazamiento_em: f32,
}

impl Global for AjusteOpticoFuenteUi {}

struct FondoVentanaActivo(WindowBackgroundAppearance);

impl Global for FondoVentanaActivo {}

pub(crate) fn fondo_ventana_actual(cx: &App) -> WindowBackgroundAppearance {
    cx.try_global::<FondoVentanaActivo>()
        .map(|fondo| fondo.0)
        .unwrap_or(WindowBackgroundAppearance::Opaque)
}

pub(crate) fn es_ventana_translucida(cx: &App) -> bool {
    fondo_ventana_actual(cx) != WindowBackgroundAppearance::Opaque
}

pub(crate) fn inicializar(directorio: &DirectorioApp, config: &AparienciaConfig, cx: &mut App) {
    bordes::registrar_esquinas_concentricas(cx);
    let mut catalogo = CatalogoApariencia::new(cx);
    catalogo.actualizar_inicio(directorio, config, cx);
    cx.set_global(catalogo);
    aplicar_apariencia_en_ventana(config, None, cx);
}

pub(crate) fn actualizar_catalogo(directorio: &DirectorioApp, cx: &mut App) {
    cx.update_global(|catalogo: &mut CatalogoApariencia, cx| catalogo.actualizar(directorio, cx));
}

/// Devuelve el desplazamiento óptico vertical (en `em`) para la fuente UI activa.
/// Reutiliza el valor en caché calculado al aplicar apariencia y solo consulta al
/// motor de texto si la familia activa cambió fuera del flujo estándar.
fn desplazamiento_optico_em(cx: &App) -> f32 {
    let familia = &cx.theme().font_family;
    if let Some(ajuste) = cx.try_global::<AjusteOpticoFuenteUi>()
        && ajuste.familia == *familia
    {
        return ajuste.desplazamiento_em;
    }
    fuentes::desplazamiento_optico_em(familia, cx)
}

/// Calcula el desplazamiento óptico vertical (en píxeles) para un texto de `tamano_texto_px`
/// usando la fuente UI activa.
pub(crate) fn desplazamiento_optico_para_texto(tamano_texto_px: f32, cx: &App) -> Pixels {
    fuentes::desplazamiento_optico_px(desplazamiento_optico_em(cx), tamano_texto_px)
}

#[cfg(test)]
pub(crate) fn establecer_desplazamiento_optico_prueba(desplazamiento_em: f32, cx: &mut App) {
    let familia = cx.theme().font_family.clone();
    cx.set_global(AjusteOpticoFuenteUi {
        familia,
        desplazamiento_em,
    });
}

/// Resuelve la apariencia de fondo de ventana para GPUI según la opacidad y el efecto configurados.
/// Con opacidad al 100% se mantiene `Opaque` para preservar el renderizado subpíxel y el rendimiento.
fn apariencia_ventana(config: &AparienciaConfig) -> WindowBackgroundAppearance {
    if config.opacidad.es_opaca() {
        WindowBackgroundAppearance::Opaque
    } else {
        match config.efecto_fondo {
            EfectoFondo::Ninguno => WindowBackgroundAppearance::Transparent,
            EfectoFondo::Desenfoque => WindowBackgroundAppearance::Blurred,
        }
    }
}

pub(crate) fn aplicar_apariencia_en_ventana(
    config: &AparienciaConfig,
    ventana_activa: Option<&mut Window>,
    cx: &mut App,
) {
    let (tema, fondo) = {
        let catalogo = cx.global::<CatalogoApariencia>();
        let resuelta = catalogo.resolver(config);
        let fondo = apariencia_ventana(&resuelta);
        let tema = construir_tema(catalogo, &resuelta);
        (tema, fondo)
    };
    let fondo_cambio = cx
        .try_global::<FondoVentanaActivo>()
        .is_none_or(|actual| actual.0 != fondo);

    actualizar_ajuste_optico(tema.font_family.clone(), cx);
    cx.set_global(FondoVentanaActivo(fondo));
    instalar_tema(tema, cx);
    if fondo_cambio {
        aplicar_fondo_ventanas(fondo, ventana_activa, cx);
    }
}

fn construir_tema(catalogo: &CatalogoApariencia, config: &AparienciaConfig) -> Theme {
    // Cada aplicación de apariencia parte del sistema, no de la anterior. Así un tema
    // parcial no hereda atributos de otro ni deja una fuente personalizada.
    let sistema = &catalogo.sistema;
    let mut tema = sistema.clone();
    if let Some(seleccion) = temas::resolver(&catalogo.temas, &config.tema) {
        tema.apply_config(&seleccion.config);
    }
    tema.font_family = config
        .fuente_ui
        .clone()
        .map(Into::into)
        .unwrap_or_else(|| sistema.font_family.clone());
    tema.mono_font_family = config
        .fuente_mono
        .clone()
        .map(Into::into)
        .unwrap_or_else(|| sistema.mono_font_family.clone());
    tema.font_size = px(config.tamano_fuente.pixeles());
    let radios = radios_bordes(config.estilo_bordes);
    tema.notification.placement = gpui_kit::Anchor::TopCenter;
    tema.radius = radios.radio;
    tema.radius_lg = radios.radio_grande;
    tema.window_radius = radios.ventana;
    transparencia::aplicar_opacidad_tema(&mut tema, config.opacidad);
    tema
}

fn actualizar_ajuste_optico(familia: SharedString, cx: &mut App) {
    if cx
        .try_global::<AjusteOpticoFuenteUi>()
        .is_some_and(|ajuste| ajuste.familia == familia)
    {
        return;
    }
    let desplazamiento_em = fuentes::desplazamiento_optico_em(&familia, cx);
    cx.set_global(AjusteOpticoFuenteUi {
        familia,
        desplazamiento_em,
    });
}

fn aplicar_fondo_ventanas(
    fondo: WindowBackgroundAppearance,
    ventana_activa: Option<&mut Window>,
    cx: &mut App,
) {
    let id_activa = ventana_activa.map(|ventana| {
        ventana.set_background_appearance(fondo);
        ventana.window_handle().window_id()
    });
    for handle in cx.windows() {
        if Some(handle.window_id()) == id_activa {
            continue;
        }
        let _ = handle.update(cx, |_, ventana, _| {
            ventana.set_background_appearance(fondo);
        });
    }
}

fn instalar_tema(mut nuevo: Theme, cx: &mut App) {
    Theme::update(cx, |actual| {
        // Al cambiar de modo GPUI recarga la configuración si conserva el
        // mismo Rc. Una copia independiente mantiene los ajustes del usuario.
        if nuevo.mode != actual.mode {
            if nuevo.is_dark() {
                Rc::make_mut(&mut nuevo.dark_theme);
            } else {
                Rc::make_mut(&mut nuevo.light_theme);
            }
        }
        *actual = nuevo;
    });
}

#[cfg(test)]
mod tests {
    use super::transparencia::OPACIDAD_MIN_POPOVER;
    use super::transparencia::tests::{colores_cercanos, componer_sobre, fondo_ventana_tema};
    use super::{
        apariencia_ventana, aplicar_apariencia_en_ventana, desplazamiento_optico_em,
        es_ventana_translucida, establecer_desplazamiento_optico_prueba, fondo_ventana_actual,
        inicializar, radios_bordes,
    };
    use gfp_config::{AparienciaConfig, DirectorioApp, EfectoFondo, EstiloBordes, OpacidadVentana};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{TestAppContext, WindowBackgroundAppearance, px};
    use tempfile::{TempDir, tempdir};

    pub(super) fn iniciar_apariencia_prueba(
        cx: &mut TestAppContext,
    ) -> (TempDir, AparienciaConfig) {
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        let base = AparienciaConfig::default();
        cx.update(gpui_kit::init);
        cx.update(|cx| inicializar(&dir, &base, cx));
        (tmp, base)
    }

    #[test]
    fn apariencia_ventana_mapea_opacidad_y_efecto_de_fondo() {
        let opaca_sin_efecto = AparienciaConfig::default();
        assert_eq!(
            apariencia_ventana(&opaca_sin_efecto),
            WindowBackgroundAppearance::Opaque
        );

        let opaca_con_blur = AparienciaConfig {
            opacidad: OpacidadVentana::nuevo(100),
            efecto_fondo: EfectoFondo::Desenfoque,
            ..Default::default()
        };
        assert_eq!(
            apariencia_ventana(&opaca_con_blur),
            WindowBackgroundAppearance::Opaque
        );

        let translucida_sin_blur = AparienciaConfig {
            opacidad: OpacidadVentana::nuevo(80),
            efecto_fondo: EfectoFondo::Ninguno,
            ..Default::default()
        };
        assert_eq!(
            apariencia_ventana(&translucida_sin_blur),
            WindowBackgroundAppearance::Transparent
        );

        let translucida_con_blur = AparienciaConfig {
            opacidad: OpacidadVentana::nuevo(80),
            efecto_fondo: EfectoFondo::Desenfoque,
            ..Default::default()
        };
        assert_eq!(
            apariencia_ventana(&translucida_con_blur),
            WindowBackgroundAppearance::Blurred
        );
    }

    #[gpui_kit::test]
    fn aplicar_apariencia_escala_superficies_sincroniza_tokens_y_restaura_opacidad(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, base) = iniciar_apariencia_prueba(cx);

        let (
            bg_opaco,
            sidebar_opaco,
            title_bar_opaco,
            sec_opaco,
            border_opaco,
            window_border_opaco,
            fg_opaco,
            popover_opaco,
        ) = cx.read(|cx| {
            assert!(!es_ventana_translucida(cx));
            let t = Theme::global(cx);
            (
                t.colors.background,
                t.colors.sidebar,
                t.colors.title_bar,
                t.colors.secondary,
                t.colors.border,
                t.colors.window_border,
                t.colors.foreground,
                t.colors.popover,
            )
        });

        let translucida = AparienciaConfig {
            opacidad: OpacidadVentana::nuevo(70),
            efecto_fondo: EfectoFondo::Desenfoque,
            ..base.clone()
        };
        cx.update(|cx| {
            establecer_desplazamiento_optico_prueba(0.42, cx);
            aplicar_apariencia_en_ventana(&translucida, None, cx);
        });

        cx.read(|cx| {
            assert_eq!(fondo_ventana_actual(cx), WindowBackgroundAppearance::Blurred);
            assert!(es_ventana_translucida(cx));
            // Sin cambio de familia UI se reutiliza el ajuste óptico en caché.
            assert!((desplazamiento_optico_em(cx) - 0.42).abs() < f32::EPSILON);

            let t = Theme::global(cx);
            let bg_ventana = fondo_ventana_tema(t);
            assert!((bg_ventana.a - bg_opaco.a * 0.70).abs() < 1e-4);
            assert_eq!(t.colors.background.a, 0.0);
            assert_eq!(t.tokens.background.color, t.colors.background);
            assert!(t.colors.sidebar.a < 0.25);
            assert_eq!(t.tokens.sidebar.color, t.colors.sidebar);
            assert!(colores_cercanos(
                componer_sobre(t.colors.sidebar, bg_opaco.to_rgb()),
                sidebar_opaco.to_rgb(),
                1e-2,
            ));
            assert!(t.colors.title_bar.a < 0.50);
            assert_eq!(t.tokens.title_bar.color, t.colors.title_bar);
            assert!(colores_cercanos(
                componer_sobre(t.colors.title_bar, bg_opaco.to_rgb()),
                title_bar_opaco.to_rgb(),
                1e-2,
            ));
            assert!(t.colors.secondary.a < 0.25);
            assert_eq!(t.tokens.secondary.color, t.colors.secondary);
            assert!(colores_cercanos(
                componer_sobre(t.colors.secondary, bg_opaco.to_rgb()),
                sec_opaco.to_rgb(),
                1e-2,
            ));
            assert!(t.colors.border.a < 0.50);
            assert_eq!(t.tokens.border.color, t.colors.border);
            assert!(colores_cercanos(
                componer_sobre(t.colors.border, bg_opaco.to_rgb()),
                border_opaco.to_rgb(),
                1e-2,
            ));
            assert!(t.colors.scrollbar.a <= 1e-4);
            // `window_border` se pinta sobre el escritorio (fuera de `Root`), por lo que escala su alfa
            // directamente con la opacidad sin diferenciarse contra el fondo del tema.
            assert!(
                (t.colors.window_border.a - window_border_opaco.a * 0.70).abs() < 1e-4,
                "alfa inesperado en window_border: {}",
                t.colors.window_border.a
            );
            assert_eq!(t.tokens.window_border.color, t.colors.window_border);
            // Texto conserva opacidad íntegra y popovers aplican el piso mínimo de legibilidad.
            assert_eq!(t.colors.foreground, fg_opaco);
            assert!((t.colors.popover.a - popover_opaco.a * OPACIDAD_MIN_POPOVER).abs() < 1e-4);
            assert_eq!(t.tokens.popover.color, t.colors.popover);
        });

        // Por encima del piso mínimo (92%), `popover` sigue exactamente la opacidad configurada.
        let translucida_suave = AparienciaConfig {
            opacidad: OpacidadVentana::nuevo(92),
            ..translucida
        };
        cx.update(|cx| aplicar_apariencia_en_ventana(&translucida_suave, None, cx));
        cx.read(|cx| {
            let t = Theme::global(cx);
            assert!((t.colors.popover.a - popover_opaco.a * 0.92).abs() < 1e-4);
            assert_eq!(t.tokens.popover.color, t.colors.popover);
        });

        // Al volver a 100% se restauran los valores exactos del tema y el fondo opaco.
        cx.update(|cx| aplicar_apariencia_en_ventana(&base, None, cx));
        cx.read(|cx| {
            assert_eq!(fondo_ventana_actual(cx), WindowBackgroundAppearance::Opaque);
            assert!(!es_ventana_translucida(cx));
            let t = Theme::global(cx);
            assert_eq!(t.colors.background, bg_opaco);
            assert_eq!(fondo_ventana_tema(t), bg_opaco);
            assert_eq!(t.tokens.background.color, bg_opaco);
            assert_eq!(t.colors.popover, popover_opaco);
            assert_eq!(t.tokens.popover.color, popover_opaco);
            assert_eq!(t.colors.sidebar, sidebar_opaco);
            assert_eq!(t.colors.title_bar, title_bar_opaco);
            assert_eq!(t.colors.secondary, sec_opaco);
            assert_eq!(t.colors.border, border_opaco);
            assert_eq!(t.colors.window_border, window_border_opaco);
            assert_eq!(t.tokens.window_border.color, window_border_opaco);
        });
    }

    #[gpui_kit::test]
    fn aplicar_apariencia_sincroniza_radios_de_componentes_y_ventana(cx: &mut TestAppContext) {
        let (_tmp, base) = iniciar_apariencia_prueba(cx);

        let mut ventana_anterior = px(-1.0);
        for estilo in EstiloBordes::TODOS {
            let radios = radios_bordes(estilo);
            assert!(radios.radio <= radios.radio_grande);
            assert!(radios.ventana > ventana_anterior);
            ventana_anterior = radios.ventana;

            let cfg = AparienciaConfig {
                estilo_bordes: estilo,
                ..base.clone()
            };
            cx.update(|cx| aplicar_apariencia_en_ventana(&cfg, None, cx));
            cx.read(|cx| {
                let t = Theme::global(cx);
                assert_eq!(t.radius, radios.radio);
                assert_eq!(t.radius_lg, radios.radio_grande);
                assert_eq!(t.window_radius, radios.ventana);
            });
        }
        assert_eq!(radios_bordes(EstiloBordes::Cuadrado).ventana, px(0.0));
        assert_eq!(radios_bordes(EstiloBordes::Sutil).ventana, px(6.0));
        assert_eq!(radios_bordes(EstiloBordes::Estandar).ventana, px(10.0));
        assert_eq!(radios_bordes(EstiloBordes::Redondeado).ventana, px(14.0));
    }
}
