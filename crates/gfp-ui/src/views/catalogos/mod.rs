mod categorias;
mod monedas;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::*;

use crate::components::{ButtonEtiquetaExt, PageHeader};
use crate::store::{AppStore, AppStoreEvent};

use self::categorias::{abrir_dialog_categoria, render_lista_categorias};
use self::monedas::{abrir_dialog_moneda, render_lista_monedas};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabCatalogo {
    Categorias,
    Monedas,
}

impl TabCatalogo {
    fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Categorias,
            _ => Self::Monedas,
        }
    }

    fn as_index(self) -> usize {
        match self {
            Self::Categorias => 0,
            Self::Monedas => 1,
        }
    }

    fn etiqueta_nuevo(self) -> &'static str {
        match self {
            Self::Categorias => "Nueva categoría",
            Self::Monedas => "Nueva moneda",
        }
    }
}

pub struct CatalogosView {
    store: Entity<AppStore>,
    tab_activa: TabCatalogo,
    _subscription: Subscription,
}

impl CatalogosView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_this, _store, _event: &AppStoreEvent, cx| {
            cx.notify();
        });
        Self {
            store,
            tab_activa: TabCatalogo::Categorias,
            _subscription: subscription,
        }
    }
}

impl Render for CatalogosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let categorias = self.store.read(cx).categorias().to_vec();
        let monedas = self.store.read(cx).monedas().to_vec();
        let store_recargar = self.store.clone();
        let store_nuevo = self.store.clone();
        let tab_activa = self.tab_activa;

        let contenido = match tab_activa {
            TabCatalogo::Categorias => render_lista_categorias(self.store.clone(), categorias.clone(), cx),
            TabCatalogo::Monedas => render_lista_monedas(self.store.clone(), monedas.clone(), cx),
        };

        v_flex()
            .size_full()
            .gap_4()
            .child(
                PageHeader::new("Catálogos")
                    .subtitle("Administra categorías de movimientos y monedas disponibles")
                    .action(
                        Button::new("catalogos-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .etiqueta("Recargar")
                            .on_click(move |_, _, cx| {
                                store_recargar.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("catalogos-nuevo")
                            .debug_selector(|| "catalogos-nuevo".into())
                            .primary()
                            .icon(IconName::Plus)
                            .etiqueta(tab_activa.etiqueta_nuevo())
                            .on_click(move |_, window, cx| match tab_activa {
                                TabCatalogo::Categorias => {
                                    abrir_dialog_categoria(store_nuevo.clone(), None, window, cx);
                                }
                                TabCatalogo::Monedas => {
                                    abrir_dialog_moneda(store_nuevo.clone(), None, window, cx);
                                }
                            }),
                    ),
            )
            .child(
                TabBar::new("catalogos-tabs")
                    .underline()
                    .selected_index(tab_activa.as_index())
                    .on_click(cx.listener(|this, idx: &usize, _window, cx| {
                        this.tab_activa = TabCatalogo::from_index(*idx);
                        cx.notify();
                    }))
                    .child(
                        Tab::new()
                            .debug_selector(|| "catalogos-tab-categorias".into())
                            .prefix(Icon::new(IconName::Tags).size_4())
                            .label(format!("Categorías ({})", categorias.len())),
                    )
                    .child(
                        Tab::new()
                            .debug_selector(|| "catalogos-tab-monedas".into())
                            .prefix(Icon::new(IconName::Coins).size_4())
                            .label(format!("Monedas ({})", monedas.len())),
                    ),
            )
            .child(contenido)
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_dominio::entidades::DireccionFlujo;
    use gpui_kit::component::Root;
    use gpui_kit::{AppContext, TestAppContext, px, size};

    use super::{CatalogosView, TabCatalogo};
    use crate::test_support::{abrir_contexto_modal, abrir_store_en_memoria, dibujar, pulsar};

    #[gpui_kit::test]
    fn catalogos_view_cambia_pestanas_abre_dialogos_y_refleja_altas_y_bajas(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, store) = abrir_store_en_memoria(cx);

        cx.update(gpui_kit::init);
        let (vista_slot, padre) = {
            let mut slot = None;
            let (_root, padre) = cx.add_window_view(|window, cx| {
                let vista = cx.new(|cx| CatalogosView::new(store.clone(), cx));
                slot = Some(vista.clone());
                Root::new(vista, window, cx)
            });
            (slot.unwrap(), padre)
        };
        padre.simulate_resize(size(px(1000.), px(700.)));
        dibujar(padre);

        // Inicia en Categorías vacía y el botón principal abre el diálogo de nueva categoría.
        assert_eq!(
            vista_slot.read_with(padre, |v, _| v.tab_activa),
            TabCatalogo::Categorias
        );
        assert!(padre.debug_bounds("cat-row-1").is_none());
        pulsar(padre, "catalogos-nuevo");
        let mut modal_cat = abrir_contexto_modal(padre, size(px(440.), px(300.)));
        assert!(modal_cat.debug_bounds("dialog-form-guardar").is_some());
        modal_cat.simulate_keystrokes("escape");
        padre.run_until_parked();
        assert_eq!(padre.windows().len(), 1);

        // Crear categoría y moneda en store se refleja en tiempo real en cada pestaña.
        let cat_id = store.update(padre, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_categoria("Servicios".into(), DireccionFlujo::Salida, cx)
                .unwrap()
                .id
        });
        dibujar(padre);
        assert_eq!(cat_id.0, 1);
        assert!(padre.debug_bounds("cat-row-1").is_some());

        // Cambiar a Monedas muestra la fila COP y el botón principal abre el diálogo de moneda.
        pulsar(padre, "catalogos-tab-monedas");
        assert_eq!(
            vista_slot.read_with(padre, |v, _| v.tab_activa),
            TabCatalogo::Monedas
        );
        assert!(padre.debug_bounds("mon-row-COP").is_some());

        pulsar(padre, "catalogos-nuevo");
        let mut modal_mon = abrir_contexto_modal(padre, size(px(440.), px(300.)));
        assert!(modal_mon.debug_bounds("dialog-form-guardar").is_some());
        modal_mon.simulate_keystrokes("escape");
        padre.run_until_parked();

        // Eliminar la moneda refresca la lista inmediatamente.
        store.update(padre, |s, cx| s.eliminar_moneda("COP", cx).unwrap());
        dibujar(padre);
        assert!(padre.debug_bounds("mon-row-COP").is_none());
    }
}
