use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme, Disableable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::PageHeader;
use crate::components::badges::tag_flujo;
use crate::store::{AppStore, AppStoreEvent};

pub struct CatalogosView {
    store: Entity<AppStore>,
    tab_activa: usize,
    _subscription: Subscription,
}

impl CatalogosView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_this, _store, _event: &AppStoreEvent, cx| {
            cx.notify();
        });
        Self {
            store,
            tab_activa: 0,
            _subscription: subscription,
        }
    }
}

impl Render for CatalogosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let categorias = self.store.read(cx).categorias().to_vec();
        let monedas = self.store.read(cx).monedas().to_vec();
        let store_ref = self.store.clone();
        let label_nuevo = if self.tab_activa == 0 {
            "Nueva categoría"
        } else {
            "Nueva moneda"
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
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_ref.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("catalogos-nuevo")
                            .primary()
                            .icon(IconName::Plus)
                            .label(label_nuevo)
                            .disabled(true),
                    ),
            )
            .child(
                TabBar::new("catalogos-tabs")
                    .underline()
                    .selected_index(self.tab_activa)
                    .on_click(cx.listener(|this, idx: &usize, _window, cx| {
                        this.tab_activa = *idx;
                        cx.notify();
                    }))
                    .child(
                        Tab::new()
                            .icon(IconName::Tags)
                            .label(format!("Categorías ({})", categorias.len())),
                    )
                    .child(
                        Tab::new()
                            .icon(IconName::Coins)
                            .label(format!("Monedas ({})", monedas.len())),
                    ),
            )
            .child(if self.tab_activa == 0 {
                if categorias.is_empty() {
                    div()
                        .p_6()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(theme.border)
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Aún no hay categorías registradas.")
                        .into_any_element()
                } else {
                    v_flex()
                        .flex_1()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(theme.border)
                        .overflow_y_scrollbar()
                        .children(categorias.into_iter().enumerate().map(|(idx, cat)| {
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .px_4()
                                .py_3()
                                .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(format!("#{}", cat.id)),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_medium()
                                                .text_color(theme.foreground)
                                                .child(cat.nombre),
                                        ),
                                )
                                .child(tag_flujo(&cat.tipo))
                        }))
                        .into_any_element()
                }
            } else if monedas.is_empty() {
                div()
                    .p_6()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Aún no hay monedas registradas.")
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .overflow_y_scrollbar()
                    .children(monedas.into_iter().enumerate().map(|(idx, moneda)| {
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .px_4()
                            .py_3()
                            .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child(moneda.codigo),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{} decimales", moneda.decimales)),
                            )
                    }))
                    .into_any_element()
            })
    }
}
