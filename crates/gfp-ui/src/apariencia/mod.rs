mod catalogo;
mod fuentes;
mod temas;

use std::rc::Rc;

use gfp_config::{AparienciaConfig, DirectorioApp, EfectoFondo, OpacidadVentana};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::theme::{Theme, ThemeToken};
use gpui_kit::{
    App, BorrowAppContext, Global, Hsla, SharedString, Window, WindowBackgroundAppearance, px,
};

pub(crate) use catalogo::CatalogoApariencia;
pub(crate) use temas::TemaDisponible;

const FACTOR_CAPA_CHROME: f32 = 0.35;
const FACTOR_CAPA_SUPERFICIE: f32 = 0.55;

macro_rules! escalar_campos {
    ($tema:expr, $factor:expr, [$($campo:ident),+ $(,)?]) => {
        $(
            escalar_token(&mut $tema.colors.$campo, &mut $tema.tokens.$campo, $factor);
        )+
    };
}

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

pub(crate) fn inicializar(directorio: &DirectorioApp, config: &AparienciaConfig, cx: &mut App) {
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
pub(crate) fn desplazamiento_optico_em(cx: &App) -> f32 {
    let familia = &cx.theme().font_family;
    if let Some(ajuste) = cx.try_global::<AjusteOpticoFuenteUi>()
        && ajuste.familia == *familia
    {
        return ajuste.desplazamiento_em;
    }
    fuentes::desplazamiento_optico_em(familia, cx)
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
    let (radio, grande) = config.estilo_bordes.radio_px();
    tema.notification.placement = gpui_kit::Anchor::TopCenter;
    tema.radius = px(radio);
    tema.radius_lg = px(grande);
    tema.window_radius = px(config.estilo_bordes.radio_ventana_px());
    aplicar_opacidad_tema(&mut tema, config.opacidad);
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

/// Escala el alfa de las superficies del tema por capas para evitar doble composición
/// sobre `Root`, preservando al 100% textos, bordes, popovers y colores semánticos.
fn aplicar_opacidad_tema(tema: &mut Theme, opacidad: OpacidadVentana) {
    if opacidad.es_opaca() {
        return;
    }

    let factor_base = opacidad.factor();
    // Chrome y contenedores pintados encima de `Root`: tinte ligero para no opacar el blur.
    let factor_chrome = factor_base * FACTOR_CAPA_CHROME;
    // Superficies secundarias (cabeceras de tabla, tarjetas destacadas, grupos): contraste suave.
    let factor_superficie = factor_base * FACTOR_CAPA_SUPERFICIE;

    escalar_campos!(tema, factor_base, [background]);
    escalar_campos!(
        tema,
        factor_chrome,
        [sidebar, title_bar, status_bar, tab_bar, table, list]
    );
    escalar_campos!(
        tema,
        factor_superficie,
        [
            secondary,
            muted,
            group_box,
            tab_bar_segmented,
            table_head,
            table_even,
            table_foot,
            list_even,
            list_head,
        ]
    );
}

fn escalar_token(color: &mut Hsla, token: &mut ThemeToken, factor: f32) {
    let factor = factor.clamp(0.0, 1.0);
    color.a = (color.a * factor).clamp(0.0, 1.0);
    *token = (*color).into();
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
    use super::{
        apariencia_ventana, aplicar_apariencia_en_ventana, desplazamiento_optico_em,
        establecer_desplazamiento_optico_prueba, fondo_ventana_actual, inicializar,
    };
    use gfp_config::{AparienciaConfig, DirectorioApp, EfectoFondo, EstiloBordes, OpacidadVentana};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{TestAppContext, WindowBackgroundAppearance, px};
    use tempfile::tempdir;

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
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        let base = AparienciaConfig::default();

        cx.update(gpui_kit::init);
        cx.update(|cx| inicializar(&dir, &base, cx));

        let (bg_opaco, sidebar_opaco, sec_opaco, fg_opaco, popover_opaco) = cx.read(|cx| {
            let t = Theme::global(cx);
            (
                t.colors.background,
                t.colors.sidebar,
                t.colors.secondary,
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
            // Sin cambio de familia UI se reutiliza el ajuste óptico en caché.
            assert!((desplazamiento_optico_em(cx) - 0.42).abs() < f32::EPSILON);

            let t = Theme::global(cx);
            assert!((t.colors.background.a - bg_opaco.a * 0.70).abs() < 1e-4);
            assert_eq!(t.tokens.background.color, t.colors.background);
            assert!((t.colors.sidebar.a - sidebar_opaco.a * 0.70 * 0.35).abs() < 1e-4);
            assert_eq!(t.tokens.sidebar.color, t.colors.sidebar);
            assert!((t.colors.secondary.a - sec_opaco.a * 0.70 * 0.55).abs() < 1e-4);
            assert_eq!(t.tokens.secondary.color, t.colors.secondary);
            // Texto y superficies flotantes conservan su opacidad íntegra.
            assert_eq!(t.colors.foreground, fg_opaco);
            assert_eq!(t.colors.popover, popover_opaco);
            assert_eq!(t.tokens.popover.color, popover_opaco);
        });

        // Al volver a 100% se restauran los valores exactos del tema y el fondo opaco.
        cx.update(|cx| aplicar_apariencia_en_ventana(&base, None, cx));
        cx.read(|cx| {
            assert_eq!(fondo_ventana_actual(cx), WindowBackgroundAppearance::Opaque);
            let t = Theme::global(cx);
            assert_eq!(t.colors.background, bg_opaco);
            assert_eq!(t.tokens.background.color, bg_opaco);
            assert_eq!(t.colors.sidebar, sidebar_opaco);
            assert_eq!(t.colors.secondary, sec_opaco);
        });
    }

    #[gpui_kit::test]
    fn aplicar_apariencia_sincroniza_radios_de_componentes_y_ventana(cx: &mut TestAppContext) {
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        let base = AparienciaConfig::default();

        cx.update(gpui_kit::init);
        cx.update(|cx| inicializar(&dir, &base, cx));

        for estilo in EstiloBordes::TODOS {
            let cfg = AparienciaConfig {
                estilo_bordes: estilo,
                ..base.clone()
            };
            cx.update(|cx| aplicar_apariencia_en_ventana(&cfg, None, cx));
            cx.read(|cx| {
                let (radio, grande) = estilo.radio_px();
                let t = Theme::global(cx);
                assert_eq!(t.radius, px(radio));
                assert_eq!(t.radius_lg, px(grande));
                assert_eq!(t.window_radius, px(estilo.radio_ventana_px()));
            });
        }
    }
}
