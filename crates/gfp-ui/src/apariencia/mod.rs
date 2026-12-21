mod catalogo;
mod fuentes;
mod temas;

use std::rc::Rc;

use gfp_config::{AparienciaConfig, DirectorioApp};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::theme::Theme;
use gpui_kit::{App, BorrowAppContext, Global, SharedString, px};

pub(crate) use catalogo::CatalogoApariencia;
pub(crate) use temas::TemaDisponible;

struct AjusteOpticoFuenteUi {
    familia: SharedString,
    desplazamiento_em: f32,
}

impl Global for AjusteOpticoFuenteUi {}

pub(crate) fn inicializar(directorio: &DirectorioApp, config: &AparienciaConfig, cx: &mut App) {
    let mut catalogo = CatalogoApariencia::new(cx);
    catalogo.actualizar_inicio(directorio, config, cx);
    cx.set_global(catalogo);
    aplicar_apariencia(config, cx);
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

pub(crate) fn aplicar_apariencia(config: &AparienciaConfig, cx: &mut App) {
    let catalogo = cx.global::<CatalogoApariencia>();
    let config = catalogo.resolver(config);
    // Cada aplicación de apariencia parte del sistema, no de la anterior. Así un tema
    // parcial no hereda atributos de otro ni deja una fuente personalizada.
    let sistema = &catalogo.sistema;
    let mut tema = sistema.clone();
    if let Some(seleccion) = temas::resolver(&catalogo.temas, &config.tema) {
        tema.apply_config(&seleccion.config);
    }
    tema.font_family = config
        .fuente_ui
        .map(Into::into)
        .unwrap_or_else(|| sistema.font_family.clone());
    tema.mono_font_family = config
        .fuente_mono
        .map(Into::into)
        .unwrap_or_else(|| sistema.mono_font_family.clone());
    tema.font_size = px(config.tamano_fuente.pixeles());
    let (radio, grande) = config.estilo_bordes.radio_px();
    tema.notification.placement = gpui_kit::Anchor::TopCenter;
    tema.radius = px(radio);
    tema.radius_lg = px(grande);
    let familia_ui = tema.font_family.clone();
    let desplazamiento_em = fuentes::desplazamiento_optico_em(&familia_ui, cx);
    cx.set_global(AjusteOpticoFuenteUi {
        familia: familia_ui,
        desplazamiento_em,
    });
    instalar_tema(tema, cx);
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
