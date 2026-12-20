use gfp_config::{AparienciaConfig, Configuracion};
use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, Entity, Window};

use crate::apariencia::{CatalogoApariencia, aplicar_apariencia};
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

/// Persiste una preferencia en disco y, solo si hubo cambio real y guardado exitoso,
/// actualiza la apariencia activa cuando corresponde.
pub(super) fn aplicar_preferencia(
    store: &Entity<AppStore>,
    cambio: impl FnOnce(&mut Configuracion),
    cx: &mut App,
) -> Result<bool, String> {
    let apariencia_anterior = store.read(cx).configuracion().apariencia.clone();
    let cambio_aplicado = store.update(cx, |datos, cx| datos.actualizar_preferencias(cambio, cx))?;
    if cambio_aplicado {
        let nueva_apariencia = store.read(cx).configuracion().apariencia.clone();
        if cambio_visual(&apariencia_anterior, &nueva_apariencia)
            && cx.has_global::<CatalogoApariencia>()
        {
            aplicar_apariencia(&nueva_apariencia, cx);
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
    match aplicar_preferencia(store, cambio, cx) {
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
    use gfp_config::{DirectorioApp, EstiloBordes, FormatoFecha, TamanoFuente};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{AppContext, TestAppContext, px};
    use std::fs;
    use tempfile::tempdir;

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
    }

    #[gpui_kit::test]
    fn aplicar_preferencia_persiste_omite_no_op_y_actualiza_tema_solo_si_corresponde(
        cx: &mut TestAppContext,
    ) {
        let tmp = tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let config = Configuracion::cargar(&dir).unwrap();
        let ruta = dir.db_por_defecto();

        cx.update(gpui_kit::init);
        cx.update(|cx| crate::apariencia::inicializar(&dir, &config.apariencia, cx));
        let store =
            cx.new(|_| AppStore::abrir(dir.clone(), config, ruta.to_str().unwrap()).unwrap());

        // Cambio visual: persiste y actualiza el tema activo.
        let aplicado = cx.update(|cx| {
            aplicar_preferencia(
                &store,
                |c| c.apariencia.tamano_fuente = TamanoFuente::nuevo(20),
                cx,
            )
        });
        assert_eq!(aplicado, Ok(true));
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));
        assert_eq!(
            Configuracion::cargar(&dir)
                .unwrap()
                .apariencia
                .tamano_fuente,
            TamanoFuente::nuevo(20)
        );

        // Repetir el mismo valor no escribe ni re-aplica.
        let repetido = cx.update(|cx| {
            aplicar_preferencia(
                &store,
                |c| c.apariencia.tamano_fuente = TamanoFuente::nuevo(20),
                cx,
            )
        });
        assert_eq!(repetido, Ok(false));

        // Cambios no visuales: persisten sin alterar el tema activo.
        let no_visual = cx.update(|cx| {
            aplicar_preferencia(
                &store,
                |c| {
                    c.formato.formato_fecha = FormatoFecha::Latam;
                    c.apariencia.sidebar_colapsada_inicio = true;
                },
                cx,
            )
        });
        assert_eq!(no_visual, Ok(true));
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));
        let en_disco = Configuracion::cargar(&dir).unwrap();
        assert_eq!(en_disco.formato.formato_fecha, FormatoFecha::Latam);
        assert!(en_disco.apariencia.sidebar_colapsada_inicio);

        // Error de disco: conserva intactos memoria, tema visual y archivo corrupto.
        fs::write(dir.archivo_config(), "[corrupto").unwrap();
        let fallido = cx.update(|cx| {
            aplicar_preferencia(
                &store,
                |c| {
                    c.formato.formato_fecha = FormatoFecha::Iso;
                    c.apariencia.tamano_fuente = TamanoFuente::nuevo(28);
                },
                cx,
            )
        });
        assert!(fallido.is_err());
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));
        store.read_with(cx, |s, _| {
            assert_eq!(s.configuracion().formato.formato_fecha, FormatoFecha::Latam);
            assert_eq!(
                s.configuracion().apariencia.tamano_fuente,
                TamanoFuente::nuevo(20)
            );
        });
        assert_eq!(fs::read_to_string(dir.archivo_config()).unwrap(), "[corrupto");
    }
}
