use gfp_config::TamanoFuente;
use gpui_kit::{App, Bounds, Pixels, Rems, Size, WeakEntity, Window, px, size};

/// Garantiza un tamaño `rem` finito y positivo para cálculos de geometría.
pub fn rem_seguro(rem: Pixels) -> Pixels {
    let valor = f32::from(rem);
    if valor.is_finite() && valor > 0.0 {
        rem
    } else {
        px(f32::from(TamanoFuente::PREDETERMINADO))
    }
}

/// Acota `valor` al rango `[minimo, maximo]` sin entrar en pánico si los límites se invierten.
pub fn acotar_seguro(valor: Pixels, minimo: Pixels, maximo: Pixels) -> Pixels {
    let (lo, hi) = if minimo <= maximo {
        (minimo, maximo)
    } else {
        (maximo, minimo)
    };
    valor.max(lo).min(hi)
}

/// Devuelve `disponible * proporcion` intentando respetar `minimo_preferido`,
/// pero sin superar nunca `disponible`.
pub fn limite_en_viewport(
    disponible: Pixels,
    proporcion: f32,
    minimo_preferido: Pixels,
) -> Pixels {
    let disponible = disponible.max(px(0.));
    let proporcion = proporcion.clamp(0.0, 1.0);
    (disponible * proporcion).max(disponible.min(minimo_preferido.max(px(0.))))
}

/// Acota el tamaño de una ventana al mínimo indicado y al área visible de la pantalla (`92% × 90%`).
pub fn acotar_tamano_a_pantalla(
    tamano: Size<Pixels>,
    minimo: Size<Pixels>,
    pantalla: Option<Size<Pixels>>,
    minimo_pantalla: Size<Pixels>,
) -> Size<Pixels> {
    let mut ancho = tamano.width.max(minimo.width);
    let mut alto = tamano.height.max(minimo.height);
    if let Some(pantalla) = pantalla {
        ancho = ancho.min(limite_en_viewport(
            pantalla.width,
            0.92,
            minimo_pantalla.width,
        ));
        alto = alto.min(limite_en_viewport(
            pantalla.height,
            0.90,
            minimo_pantalla.height,
        ));
    }
    size(ancho, alto)
}

/// Calcula una altura máxima segura para menús desplegables acotada al viewport.
pub fn altura_maxima_menu(window: &Window, tope: Rems) -> Pixels {
    altura_maxima_menu_para(window.viewport_size().height, window.rem_size(), tope)
}

fn altura_maxima_menu_para(viewport_h: Pixels, rem: Pixels, tope: Rems) -> Pixels {
    let rem = rem_seguro(rem);
    let limite = limite_en_viewport(viewport_h, 0.45, rem * 4.);
    tope.to_pixels(rem).min(limite).max(px(1.))
}

/// Convierte un ancho en píxeles a unidades `rem` de forma segura (sin división por cero ni `NaN`).
pub fn ancho_en_rems(ancho: Pixels, rem: Pixels) -> f32 {
    let ancho = f32::from(ancho);
    let rem = f32::from(rem_seguro(rem));
    if ancho.is_finite() && ancho > 0.0 {
        ancho / rem
    } else {
        0.0
    }
}

/// Observa el ancho útil de un contenedor en `on_prepaint` y actualiza la distribución
/// de la vista solo cuando cambia, evitando bucles de renderizado.
pub fn sincronizar_por_ancho_util<V: 'static, D: Copy + Eq + 'static>(
    vista: WeakEntity<V>,
    actual: D,
    calcular: fn(Pixels, Pixels) -> D,
    aplicar: fn(&mut V, D),
) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    move |bounds, window, _| {
        let nueva = calcular(bounds.size.width, window.rem_size());
        if nueva != actual {
            let vista = vista.clone();
            window.on_next_frame(move |_, cx| {
                let _ = vista.update(cx, |this, cx| {
                    aplicar(this, nueva);
                    cx.notify();
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::rems;

    #[test]
    fn rem_seguro_recupera_valores_no_validos() {
        assert_eq!(rem_seguro(px(20.)), px(20.));
        assert_eq!(rem_seguro(px(0.)), px(16.));
        assert_eq!(rem_seguro(px(-4.)), px(16.));
        assert_eq!(rem_seguro(px(f32::NAN)), px(16.));
        assert_eq!(rem_seguro(px(f32::INFINITY)), px(16.));
    }

    #[test]
    fn acotar_seguro_nunca_entra_en_panico_con_limites_invertidos() {
        assert_eq!(acotar_seguro(px(50.), px(100.), px(20.)), px(50.));
        assert_eq!(acotar_seguro(px(200.), px(100.), px(20.)), px(100.));
        assert_eq!(acotar_seguro(px(5.), px(100.), px(20.)), px(20.));
    }

    #[test]
    fn limite_en_viewport_nunca_supera_el_espacio_disponible() {
        assert_eq!(limite_en_viewport(px(1000.), 0.3, px(160.)), px(300.));
        assert_eq!(limite_en_viewport(px(400.), 0.3, px(160.)), px(160.));
        assert_eq!(limite_en_viewport(px(120.), 0.3, px(160.)), px(120.));
        assert_eq!(limite_en_viewport(px(0.), 0.3, px(160.)), px(0.));
    }

    #[test]
    fn acotar_tamano_a_pantalla_respeta_minimos_y_limites_de_pantalla() {
        let min = size(px(280.), px(180.));
        let min_pantalla = size(px(320.), px(200.));
        assert_eq!(
            acotar_tamano_a_pantalla(size(px(100.), px(80.)), min, None, min_pantalla),
            min
        );
        assert_eq!(
            acotar_tamano_a_pantalla(
                size(px(520.), px(480.)),
                min,
                Some(size(px(1920.), px(1080.))),
                min_pantalla,
            ),
            size(px(520.), px(480.))
        );
        let grande = acotar_tamano_a_pantalla(
            size(px(1800.), px(1200.)),
            min,
            Some(size(px(1366.), px(768.))),
            min_pantalla,
        );
        assert!(grande.width <= px(1366. * 0.92 + 0.01));
        assert!(grande.height <= px(768. * 0.90 + 0.01));

        let diminuta = acotar_tamano_a_pantalla(
            size(px(520.), px(480.)),
            min,
            Some(size(px(300.), px(190.))),
            min_pantalla,
        );
        assert!(diminuta.width <= px(300.));
        assert!(diminuta.height <= px(190.));
    }

    #[test]
    fn altura_maxima_menu_siempre_es_positiva_y_acotada() {
        assert_eq!(
            altura_maxima_menu_para(px(720.), px(16.), rems(14.)),
            px(224.)
        );
        assert_eq!(
            altura_maxima_menu_para(px(300.), px(16.), rems(14.)),
            px(135.)
        );
        assert_eq!(altura_maxima_menu_para(px(0.), px(16.), rems(14.)), px(1.));
    }
}
