use gfp_config::{AparienciaConfig, Configuracion};
use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, Entity, Window};

use crate::apariencia::{CatalogoApariencia, aplicar_apariencia_en_ventana};
use crate::store::AppStore;

/// Determina si el cambio de apariencia altera la ventana actual.
/// El estado inicial de la barra lateral solo surte efecto al abrir GFP.
pub(super) fn cambio_visual(anterior: &AparienciaConfig, nueva: &AparienciaConfig) -> bool {
    let mut anterior = anterior.clone();
    anterior.sidebar_colapsada_inicio = nueva.sidebar_colapsada_inicio;
    anterior != *nueva
}

/// Resuelve los recursos de apariencia contra el catálogo cargado si existe.
pub(super) fn configuracion_visible(config: &Configuracion, cx: &App) -> Configuracion {
    let mut visible = config.clone();
    if let Some(catalogo) = cx.try_global::<CatalogoApariencia>() {
        visible.apariencia = catalogo.resolver(&visible.apariencia);
    }
    visible
}

/// Aplica una vista previa temporal de apariencia en la ventana activa sin persistir en disco.
pub(super) fn previsualizar_apariencia_en_ventana(
    apariencia: &AparienciaConfig,
    window: &mut Window,
    cx: &mut App,
) {
    if cx.has_global::<CatalogoApariencia>() {
        aplicar_apariencia_en_ventana(apariencia, Some(window), cx);
    }
}

fn aplicar_preferencia_con_ventana(
    store: &Entity<AppStore>,
    cambio: impl FnOnce(&mut Configuracion),
    ventana_activa: Option<&mut Window>,
    cx: &mut App,
) -> Result<bool, String> {
    let apariencia_anterior = store.read(cx).configuracion().apariencia.clone();
    let cambio_aplicado = store.update(cx, |datos, cx| datos.actualizar_preferencias(cambio, cx))?;
    if cambio_aplicado {
        let nueva_apariencia = store.read(cx).configuracion().apariencia.clone();
        if cambio_visual(&apariencia_anterior, &nueva_apariencia)
            && cx.has_global::<CatalogoApariencia>()
        {
            aplicar_apariencia_en_ventana(&nueva_apariencia, ventana_activa, cx);
        }
    }
    Ok(cambio_aplicado)
}

/// Aplica una preferencia de inmediato y notifica el error en la ventana activa si falla.
pub(super) fn aplicar_preferencia_en_ventana(
    store: &Entity<AppStore>,
    cambio: impl FnOnce(&mut Configuracion),
    window: &mut Window,
    cx: &mut App,
) -> bool {
    match aplicar_preferencia_con_ventana(store, cambio, Some(window), cx) {
        Ok(aplicado) => aplicado,
        Err(error) => {
            window.push_notification(Notification::error(error), cx);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::abrir_store_en_disco;
    use gfp_config::{EfectoFondo, EstiloBordes, FormatoFecha, OpacidadVentana, TamanoFuente};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{TestAppContext, px};
    use std::fs;

    fn aplicar_preferencia(
        store: &Entity<AppStore>,
        cambio: impl FnOnce(&mut Configuracion),
        cx: &mut App,
    ) -> Result<bool, String> {
        aplicar_preferencia_con_ventana(store, cambio, None, cx)
    }

    #[test]
    fn solo_los_cambios_visuales_requieren_actualizar_apariencia() {
        let base = AparienciaConfig::default();

        let mut mismo = base.clone();
        assert!(!cambio_visual(&base, &mismo));

        mismo.sidebar_colapsada_inicio = !base.sidebar_colapsada_inicio;
        assert!(!cambio_visual(&base, &mismo));

        let mut tema = base.clone();
        tema.tema = "Neon".into();
        assert!(cambio_visual(&base, &tema));

        let mut fuente_ui = base.clone();
        fuente_ui.fuente_ui = Some("Inter".into());
        assert!(cambio_visual(&base, &fuente_ui));

        let mut fuente_mono = base.clone();
        fuente_mono.fuente_mono = Some("DejaVu Sans Mono".into());
        assert!(cambio_visual(&base, &fuente_mono));

        let mut tamano = base.clone();
        tamano.tamano_fuente = TamanoFuente::nuevo(20);
        assert!(cambio_visual(&base, &tamano));

        let mut bordes = base.clone();
        bordes.estilo_bordes = EstiloBordes::Redondeado;
        assert!(cambio_visual(&base, &bordes));

        let mut opacidad = base.clone();
        opacidad.opacidad = OpacidadVentana::nuevo(80);
        assert!(cambio_visual(&base, &opacidad));

        let mut efecto = base.clone();
        efecto.efecto_fondo = EfectoFondo::Desenfoque;
        assert!(cambio_visual(&base, &efecto));
    }

    #[gpui_kit::test]
    fn aplicar_preferencia_actualiza_tema_solo_ante_cambios_visuales_exitosos(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let apariencia_inicial = store.read_with(cx, |s, _| s.configuracion().apariencia.clone());

        cx.update(gpui_kit::init);
        cx.update(|cx| crate::apariencia::inicializar(&dir, &apariencia_inicial, cx));

        // Cambio visual: devuelve Ok(true) y actualiza el tema activo.
        assert_eq!(
            cx.update(|cx| {
                aplicar_preferencia(
                    &store,
                    |c| c.apariencia.tamano_fuente = TamanoFuente::nuevo(20),
                    cx,
                )
            }),
            Ok(true)
        );
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));

        // Repetir el mismo valor no re-aplica.
        assert_eq!(
            cx.update(|cx| {
                aplicar_preferencia(
                    &store,
                    |c| c.apariencia.tamano_fuente = TamanoFuente::nuevo(20),
                    cx,
                )
            }),
            Ok(false)
        );

        // Cambios no visuales no alteran el tema activo.
        assert_eq!(
            cx.update(|cx| {
                aplicar_preferencia(
                    &store,
                    |c| {
                        c.formato.formato_fecha = FormatoFecha::Latam;
                        c.apariencia.sidebar_colapsada_inicio = true;
                    },
                    cx,
                )
            }),
            Ok(true)
        );
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));

        // Ante error al persistir, el tema visual permanece intacto.
        fs::write(dir.archivo_config(), "[corrupto").unwrap();
        assert!(
            cx.update(|cx| {
                aplicar_preferencia(
                    &store,
                    |c| c.apariencia.tamano_fuente = TamanoFuente::nuevo(28),
                    cx,
                )
            })
            .is_err()
        );
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));
    }
}
