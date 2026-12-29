use gfp_config::{Configuracion, DirectorioApp};
use gfp_updater::ActualizacionDisponible;
use gpui_kit::{AppContext, Entity, TestAppContext};
use tempfile::{TempDir, tempdir};

use crate::store::AppStore;

pub(crate) fn info_actualizacion_prueba(version: &str) -> ActualizacionDisponible {
    ActualizacionDisponible {
        version: version.into(),
        tag: format!("v{version}"),
        url_descarga: format!(
            "https://github.com/NicoGxon/Gfp/releases/download/v{version}/gfp.tar.gz"
        ),
        sha256: "a".repeat(64),
        tamano_bytes: Some(1024),
        url_notas: None,
    }
}

pub(crate) fn abrir_store_en_memoria(cx: &mut TestAppContext) -> (TempDir, Entity<AppStore>) {
    abrir_store_en_memoria_con_config(Configuracion::default(), cx)
}

pub(crate) fn abrir_store_en_memoria_con_config(
    config: Configuracion,
    cx: &mut TestAppContext,
) -> (TempDir, Entity<AppStore>) {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let store = AppStore::abrir(dir, config, ":memory:").unwrap();
    (tmp, cx.new(|_| store))
}

pub(crate) fn abrir_store_en_disco(
    cx: &mut TestAppContext,
) -> (TempDir, DirectorioApp, Entity<AppStore>) {
    let tmp = tempdir().unwrap();
    let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
    let config = Configuracion::cargar(&dir).unwrap();
    let ruta = dir.db_por_defecto();
    let store = AppStore::abrir(dir.clone(), config, ruta.to_str().unwrap()).unwrap();
    (tmp, dir, cx.new(|_| store))
}

pub(crate) fn abrir_ventana_prueba(
    cx: &mut TestAppContext,
) -> &mut gpui_kit::VisualTestContext {
    cx.update(gpui_kit::init);
    let (_root, ventana) = cx.add_window_view(|window, cx| {
        let vista = cx.new(|_| gpui_kit::Empty);
        gpui_kit::component::Root::new(vista, window, cx)
    });
    ventana
}

#[cfg(debug_assertions)]
pub(crate) fn dibujar(cx: &mut gpui_kit::VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}

#[cfg(debug_assertions)]
pub(crate) fn aplicar_desplazamiento_optico_y_dibujar<V: 'static>(
    vista: &Entity<V>,
    rem: gpui_kit::Pixels,
    offset_em: f32,
    cx: &mut gpui_kit::VisualTestContext,
) {
    cx.update(|window, cx| {
        crate::apariencia::establecer_desplazamiento_optico_prueba(offset_em, cx);
        window.set_rem_size(rem);
        vista.update(cx, |_, cx| cx.notify());
    });
    dibujar(cx);
}

#[cfg(debug_assertions)]
pub(crate) fn pulsar(cx: &mut gpui_kit::VisualTestContext, selector: &'static str) {
    let centro = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_click(centro, gpui_kit::Modifiers::default());
    dibujar(cx);
}

#[cfg(debug_assertions)]
pub(crate) fn pulsar_y_cerrar(cx: &mut gpui_kit::VisualTestContext, selector: &'static str) {
    let centro = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_click(centro, gpui_kit::Modifiers::default());
    cx.run_until_parked();
}

#[cfg(debug_assertions)]
pub(crate) fn abrir_contexto_modal(
    cx: &gpui_kit::TestAppContext,
    tamano: gpui_kit::Size<gpui_kit::Pixels>,
) -> gpui_kit::VisualTestContext {
    cx.run_until_parked();
    let ventanas = cx.windows();
    assert!(
        ventanas.len() >= 2,
        "se esperaba una ventana modal abierta (ventanas activas: {})",
        ventanas.len()
    );
    let mut modal = gpui_kit::VisualTestContext::from_window(*ventanas.last().unwrap(), cx);
    modal.simulate_resize(tamano);
    dibujar(&mut modal);
    modal
}
