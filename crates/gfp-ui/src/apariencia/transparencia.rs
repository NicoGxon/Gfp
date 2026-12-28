use gfp_config::OpacidadVentana;
use gpui_kit::component::theme::{Theme, ThemeToken};
use gpui_kit::{Hsla, Rgba};

/// Piso de opacidad para menús desplegables y popovers (como el calendario), de modo que
/// acompañen la estética translúcida sin perder legibilidad al flotar sobre otros textos.
pub(super) const OPACIDAD_MIN_POPOVER: f32 = 0.85;

macro_rules! diferenciar_campos {
    ($tema:expr, $fondo:expr, [$($campo:ident),+ $(,)?]) => {
        $(
            diferenciar_token(&mut $tema.colors.$campo, &mut $tema.tokens.$campo, $fondo);
        )+
    };
}

/// Ajusta el tema para ventanas translúcidas:
/// - `tokens.background` recibe la opacidad elegida (pintada por `Root`), mientras que
///   `colors.background` queda transparente para que `Theme::input_background()` en temas
///   claros no vuelva a componer el fondo sobre `Root` en botones `outline`, `Input`, `Checkbox` y `Radio`.
/// - `popover` (desplegables y calendario) sigue la opacidad con un piso mínimo de legibilidad.
/// - `window_border` escala su alfa con la opacidad elegida porque `WindowBorder` lo pinta
///   sobre el escritorio (fondo transparente), no sobre `Root`.
/// - El resto de superficies, bordes internos y scrollbars se descomponen a su tinte diferencial de alfa mínimo.
pub(super) fn aplicar_opacidad_tema(tema: &mut Theme, opacidad: OpacidadVentana) {
    if opacidad.es_opaca() {
        return;
    }

    let factor = opacidad.factor();
    let fondo_opaco = tema.colors.background;
    let fondo_transparente = Hsla {
        a: 0.0,
        ..fondo_opaco
    };
    let fondo_ventana = escalar_alfa(fondo_opaco, factor);
    tema.colors.background = fondo_transparente;
    // `ThemeTokens::reconcile` conserva el `Background` cuando `color == colors.background`.
    tema.tokens.background = ThemeToken::new(fondo_transparente, fondo_ventana.into());

    escalar_token(
        &mut tema.colors.popover,
        &mut tema.tokens.popover,
        factor.max(OPACIDAD_MIN_POPOVER),
    );
    escalar_token(
        &mut tema.colors.window_border,
        &mut tema.tokens.window_border,
        factor,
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
            button,
            button_hover,
            button_active,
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
            scrollbar,
            scrollbar_thumb,
            scrollbar_thumb_hover,
            border,
            input,
            sidebar_border,
            title_bar_border,
            status_bar_border,
            table_row_border,
            chart_grid,
        ]
    );
}

fn escalar_alfa(color: Hsla, factor: f32) -> Hsla {
    let factor = factor.clamp(0.0, 1.0);
    Hsla {
        a: (color.a * factor).clamp(0.0, 1.0),
        ..color
    }
}

fn escalar_token(color: &mut Hsla, token: &mut ThemeToken, factor: f32) {
    *color = escalar_alfa(*color, factor);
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

#[cfg(test)]
pub(super) mod tests {
    use gfp_config::{AparienciaConfig, EfectoFondo, OpacidadVentana};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{App, Hsla, Rgba, TestAppContext};

    use super::{OPACIDAD_MIN_POPOVER, tinte_diferencial};
    use crate::apariencia::{CatalogoApariencia, aplicar_apariencia_en_ventana};

    pub(crate) fn fondo_ventana_tema(t: &Theme) -> Hsla {
        t.tokens
            .background
            .background
            .as_solid()
            .expect("fondo de ventana sólido")
    }

    pub(in crate::apariencia) fn componer_sobre(capa: Hsla, base: Rgba) -> Rgba {
        let fg = capa.to_rgb();
        let a = fg.a.clamp(0.0, 1.0);
        Rgba {
            r: a * fg.r + (1.0 - a) * base.r,
            g: a * fg.g + (1.0 - a) * base.g,
            b: a * fg.b + (1.0 - a) * base.b,
            a: 1.0,
        }
    }

    pub(in crate::apariencia) fn colores_cercanos(a: Rgba, b: Rgba, tol: f32) -> bool {
        (a.r - b.r).abs() <= tol && (a.g - b.g).abs() <= tol && (a.b - b.b).abs() <= tol
    }

    fn luminancia_rgba(c: Rgba) -> f32 {
        0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
    }

    fn capturar_capas(cx: &App) -> (Hsla, [(&'static str, Hsla); 4]) {
        let t = Theme::global(cx);
        (
            fondo_ventana_tema(t),
            [
                ("secondary", t.colors.secondary),
                ("sidebar", t.colors.sidebar),
                ("title_bar", t.colors.title_bar),
                ("border", t.colors.border),
            ],
        )
    }

    #[test]
    fn tinte_diferencial_conserva_contraste_en_temas_claros_y_oscuros_sobre_cualquier_fondo() {
        let blanco = Hsla::from(Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        });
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
            let wallpaper = Rgba {
                r: w,
                g: w,
                b: w,
                a: 1.0,
            };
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
            let wallpaper = Rgba {
                r: w,
                g: w,
                b: w,
                a: 1.0,
            };
            let root = componer_sobre(
                Hsla {
                    a: 0.75,
                    ..negro_suave
                },
                wallpaper,
            );
            let tarjeta = componer_sobre(tinte_oscuro, root);
            assert!(
                luminancia_rgba(tarjeta) > luminancia_rgba(root) + 0.05,
                "en modo oscuro sobre wallpaper {w}, la tarjeta destacada debe seguir más clara"
            );
        }
    }

    #[gpui_kit::test]
    fn todos_los_temas_conservan_signo_de_contraste_bajo_opacidad(cx: &mut TestAppContext) {
        let (_tmp, base) = crate::apariencia::tests::iniciar_apariencia_prueba(cx);

        let nombres: Vec<String> = cx.read(|cx| {
            cx.global::<CatalogoApariencia>()
                .temas
                .iter()
                .map(|t| t.nombre.clone())
                .collect()
        });
        assert!(
            nombres.len() >= 30,
            "debe cubrir Light, Dark y todos los temas embebidos"
        );

        for nombre in nombres {
            let opaco_cfg = AparienciaConfig {
                tema: nombre.clone(),
                opacidad: OpacidadVentana::nuevo(100),
                ..base.clone()
            };
            cx.update(|cx| aplicar_apariencia_en_ventana(&opaco_cfg, None, cx));
            let (bg_opaco, capas_opacas) = cx.read(capturar_capas);

            let translucido_cfg = AparienciaConfig {
                opacidad: OpacidadVentana::nuevo(75),
                efecto_fondo: EfectoFondo::Desenfoque,
                ..opaco_cfg
            };
            cx.update(|cx| aplicar_apariencia_en_ventana(&translucido_cfg, None, cx));
            let (bg_trans, capas_trans) = cx.read(capturar_capas);

            // `input_background()`, carril de scrollbar y `popover` no deben duplicar fondo ni quedar opacos al 100%.
            cx.read(|cx| {
                let t = Theme::global(cx);
                let input_bg = t.input_background();
                if !t.is_dark() {
                    assert_eq!(
                        input_bg.a, 0.0,
                        "tema claro '{nombre}': input_background debe ser transparente para no duplicar Root"
                    );
                } else {
                    assert!(
                        input_bg.a <= 0.35,
                        "tema oscuro '{nombre}': input_background demasiado opaco ({})",
                        input_bg.a
                    );
                }
                assert!(
                    t.colors.scrollbar.a <= 1e-4,
                    "tema '{nombre}': el carril del scrollbar debe ser transparente (a={})",
                    t.colors.scrollbar.a
                );
                assert!(
                    (t.colors.popover.a - OPACIDAD_MIN_POPOVER).abs() < 1e-3,
                    "tema '{nombre}': popover debe respetar el piso de legibilidad ({})",
                    t.colors.popover.a
                );
                assert!(
                    (t.colors.window_border.a - 0.75).abs() < 1e-3,
                    "tema '{nombre}': window_border debe escalar su alfa con la opacidad ({})",
                    t.colors.window_border.a
                );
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
                    let wallpaper = Rgba {
                        r: w,
                        g: w,
                        b: w,
                        a: 1.0,
                    };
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
