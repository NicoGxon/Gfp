mod catalogo;
mod fuentes;
mod temas;

use std::rc::Rc;

use gfp_config::{AparienciaConfig, DirectorioApp, EfectoFondo, OpacidadVentana};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::theme::{Theme, ThemeToken};
use gpui_kit::{
    App, BorrowAppContext, Global, Hsla, Rgba, SharedString, Window, WindowBackgroundAppearance,
    px,
};

pub(crate) use catalogo::CatalogoApariencia;
pub(crate) use temas::TemaDisponible;

macro_rules! diferenciar_campos {
    ($tema:expr, $fondo:expr, [$($campo:ident),+ $(,)?]) => {
        $(
            diferenciar_token(&mut $tema.colors.$campo, &mut $tema.tokens.$campo, $fondo);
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

/// Ajusta el tema para ventanas translúcidas: `background` toma la opacidad elegida y las
/// superficies superpuestas sobre `Root` se descomponen a su tinte diferencial de alfa mínimo
/// para preservar el contraste en temas claros y oscuros sin doble opacidad.
fn aplicar_opacidad_tema(tema: &mut Theme, opacidad: OpacidadVentana) {
    if opacidad.es_opaca() {
        return;
    }

    let fondo_opaco = tema.colors.background;
    escalar_token(
        &mut tema.colors.background,
        &mut tema.tokens.background,
        opacidad.factor(),
    );
    diferenciar_campos!(
        tema,
        fondo_opaco,
        [
            sidebar,
            title_bar,
            status_bar,
            tab_bar,
            table,
            list,
            secondary,
            secondary_hover,
            secondary_active,
            button_secondary,
            button_secondary_hover,
            button_secondary_active,
            muted,
            accent,
            sidebar_accent,
            group_box,
            tab_bar_segmented,
            table_head,
            table_even,
            table_foot,
            table_hover,
            list_even,
            list_head,
            list_hover,
            border,
            input,
            sidebar_border,
            title_bar_border,
            status_bar_border,
            table_row_border,
            window_border,
            chart_grid,
        ]
    );
}

fn escalar_token(color: &mut Hsla, token: &mut ThemeToken, factor: f32) {
    let factor = factor.clamp(0.0, 1.0);
    color.a = (color.a * factor).clamp(0.0, 1.0);
    *token = (*color).into();
}

fn diferenciar_token(color: &mut Hsla, token: &mut ThemeToken, fondo_opaco: Hsla) {
    *color = tinte_diferencial(fondo_opaco, *color);
    *token = (*color).into();
}

/// Convierte un color de superficie diseñado sobre `fondo` en el tinte semitransparente
/// equivalente de menor alfa posible (inversa de Porter-Duff `source-over`).
///
/// Sobre el `fondo` opaco reproduce exactamente el color efectivo original; sobre un
/// `Root` translúcido evita la cancelación/inversión del contraste en temas claros y oscuros.
fn tinte_diferencial(fondo: Hsla, destino: Hsla) -> Hsla {
    let a_orig = destino.a.clamp(0.0, 1.0);
    if a_orig <= 1e-4 {
        return Hsla { a: 0.0, ..destino };
    }

    let bg = fondo.to_rgb();
    let dst = destino.to_rgb();
    let bg_rgb = [bg.r, bg.g, bg.b];
    // Color efectivo que `destino` produce al componerse sobre `fondo` en modo opaco.
    let eff_rgb = [
        a_orig * dst.r + (1.0 - a_orig) * bg.r,
        a_orig * dst.g + (1.0 - a_orig) * bg.g,
        a_orig * dst.b + (1.0 - a_orig) * bg.b,
    ];

    let mut alfa_min = 0.0_f32;
    for i in 0..3 {
        let delta = eff_rgb[i] - bg_rgb[i];
        let margen = if delta < 0.0 {
            bg_rgb[i]
        } else {
            1.0 - bg_rgb[i]
        };
        if margen > 1e-6 {
            alfa_min = alfa_min.max(delta.abs() / margen);
        }
    }
    let alfa = alfa_min.clamp(0.0, 1.0);
    if alfa <= 1e-4 {
        return Hsla { a: 0.0, ..destino };
    }

    let canal = |i: usize| (bg_rgb[i] + (eff_rgb[i] - bg_rgb[i]) / alfa).clamp(0.0, 1.0);
    Hsla::from(Rgba {
        r: canal(0),
        g: canal(1),
        b: canal(2),
        a: alfa,
    })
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
        tinte_diferencial,
    };
    use gfp_config::{AparienciaConfig, DirectorioApp, EfectoFondo, EstiloBordes, OpacidadVentana};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{Hsla, Rgba, TestAppContext, WindowBackgroundAppearance, px};
    use tempfile::tempdir;

    fn componer_sobre(capa: Hsla, base: Rgba) -> Rgba {
        let fg = capa.to_rgb();
        let a = fg.a.clamp(0.0, 1.0);
        Rgba {
            r: a * fg.r + (1.0 - a) * base.r,
            g: a * fg.g + (1.0 - a) * base.g,
            b: a * fg.b + (1.0 - a) * base.b,
            a: 1.0,
        }
    }

    fn luminancia_rgba(c: Rgba) -> f32 {
        0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
    }

    fn colores_cercanos(a: Rgba, b: Rgba, tol: f32) -> bool {
        (a.r - b.r).abs() <= tol && (a.g - b.g).abs() <= tol && (a.b - b.b).abs() <= tol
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
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        let base = AparienciaConfig::default();

        cx.update(gpui_kit::init);
        cx.update(|cx| inicializar(&dir, &base, cx));

        let (
            bg_opaco,
            sidebar_opaco,
            title_bar_opaco,
            sec_opaco,
            border_opaco,
            fg_opaco,
            popover_opaco,
        ) = cx.read(|cx| {
            let t = Theme::global(cx);
            (
                t.colors.background,
                t.colors.sidebar,
                t.colors.title_bar,
                t.colors.secondary,
                t.colors.border,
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
            assert_eq!(t.colors.title_bar, title_bar_opaco);
            assert_eq!(t.colors.secondary, sec_opaco);
            assert_eq!(t.colors.border, border_opaco);
        });
    }

    #[test]
    fn tinte_diferencial_conserva_contraste_en_temas_claros_y_oscuros_sobre_cualquier_fondo() {
        let blanco = Hsla::from(Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 });
        let gris_claro = Hsla::from(Rgba {
            r: 229.0 / 255.0,
            g: 229.0 / 255.0,
            b: 229.0 / 255.0,
            a: 1.0,
        });
        let tinte_claro = tinte_diferencial(blanco, gris_claro);
        assert!(colores_cercanos(
            componer_sobre(tinte_claro, blanco.to_rgb()),
            gris_claro.to_rgb(),
            1e-3,
        ));
        // Igual al fondo -> completamente transparente (sin doble opacidad).
        assert_eq!(tinte_diferencial(blanco, blanco).a, 0.0);

        // Sobre wallpapers oscuro, medio y claro, `Light` nunca invierte ni pierde su acento.
        for w in [0.15_f32, 0.50, 0.85] {
            let wallpaper = Rgba { r: w, g: w, b: w, a: 1.0 };
            let root = componer_sobre(Hsla { a: 0.75, ..blanco }, wallpaper);
            let tarjeta = componer_sobre(tinte_claro, root);
            assert!(
                luminancia_rgba(tarjeta) < luminancia_rgba(root) - 0.05,
                "en modo claro sobre wallpaper {w}, la tarjeta destacada debe seguir más oscura"
            );
        }

        // En modo oscuro, una superficie más clara sigue siendo más clara incluso sobre wallpaper blanco.
        let negro_suave = Hsla::from(Rgba {
            r: 10.0 / 255.0,
            g: 10.0 / 255.0,
            b: 10.0 / 255.0,
            a: 1.0,
        });
        let gris_oscuro = Hsla::from(Rgba {
            r: 38.0 / 255.0,
            g: 38.0 / 255.0,
            b: 38.0 / 255.0,
            a: 1.0,
        });
        let tinte_oscuro = tinte_diferencial(negro_suave, gris_oscuro);
        for w in [0.15_f32, 0.50, 0.85] {
            let wallpaper = Rgba { r: w, g: w, b: w, a: 1.0 };
            let root = componer_sobre(Hsla { a: 0.75, ..negro_suave }, wallpaper);
            let tarjeta = componer_sobre(tinte_oscuro, root);
            assert!(
                luminancia_rgba(tarjeta) > luminancia_rgba(root) + 0.05,
                "en modo oscuro sobre wallpaper {w}, la tarjeta destacada debe seguir más clara"
            );
        }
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

    #[gpui_kit::test]
    fn todos_los_temas_conservan_signo_de_contraste_bajo_opacidad(cx: &mut TestAppContext) {
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_path_buf()).unwrap();
        let base = AparienciaConfig::default();

        cx.update(gpui_kit::init);
        cx.update(|cx| inicializar(&dir, &base, cx));

        let nombres: Vec<String> = cx.read(|cx| {
            cx.global::<super::CatalogoApariencia>()
                .temas
                .iter()
                .map(|t| t.nombre.clone())
                .collect()
        });
        assert!(nombres.len() >= 30, "debe cubrir Light, Dark y todos los temas embebidos");

        for nombre in nombres {
            let opaco_cfg = AparienciaConfig {
                tema: nombre.clone(),
                opacidad: OpacidadVentana::nuevo(100),
                ..base.clone()
            };
            cx.update(|cx| aplicar_apariencia_en_ventana(&opaco_cfg, None, cx));
            let (bg_opaco, capas_opacas) = cx.read(|cx| {
                let t = Theme::global(cx);
                (
                    t.colors.background,
                    [
                        ("secondary", t.colors.secondary),
                        ("sidebar", t.colors.sidebar),
                        ("title_bar", t.colors.title_bar),
                        ("border", t.colors.border),
                    ],
                )
            });

            let translucido_cfg = AparienciaConfig {
                opacidad: OpacidadVentana::nuevo(75),
                efecto_fondo: EfectoFondo::Desenfoque,
                ..opaco_cfg
            };
            cx.update(|cx| aplicar_apariencia_en_ventana(&translucido_cfg, None, cx));
            let (bg_trans, capas_trans) = cx.read(|cx| {
                let t = Theme::global(cx);
                (
                    t.colors.background,
                    [
                        ("secondary", t.colors.secondary),
                        ("sidebar", t.colors.sidebar),
                        ("title_bar", t.colors.title_bar),
                        ("border", t.colors.border),
                    ],
                )
            });

            let bg_rgb = bg_opaco.to_rgb();
            for ((etiqueta, orig), (_, trans)) in capas_opacas.into_iter().zip(capas_trans) {
                let esperado = componer_sobre(orig, bg_rgb);
                let recompuesto = componer_sobre(trans, bg_rgb);
                assert!(
                    colores_cercanos(recompuesto, esperado, 1e-2),
                    "tema '{nombre}' token '{etiqueta}': recomposición {recompuesto:?} != {esperado:?}"
                );

                let delta_opaco = luminancia_rgba(esperado) - luminancia_rgba(bg_rgb);
                if delta_opaco.abs() < 0.02 {
                    continue;
                }
                for w in [0.15_f32, 0.50, 0.85] {
                    let wallpaper = Rgba { r: w, g: w, b: w, a: 1.0 };
                    let root = componer_sobre(bg_trans, wallpaper);
                    let compuesto = componer_sobre(trans, root);
                    let delta_trans = luminancia_rgba(compuesto) - luminancia_rgba(root);
                    assert!(
                        delta_trans.signum() == delta_opaco.signum()
                            && delta_trans.abs() >= delta_opaco.abs() * 0.45,
                        "tema '{nombre}' token '{etiqueta}' sobre wallpaper {w}: \
                         delta_opaco={delta_opaco:.4}, delta_trans={delta_trans:.4}"
                    );
                }
            }
        }
    }
}
