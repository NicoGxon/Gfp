use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, StyledExt, h_flex, v_flex};
use gpui_kit::*;

use crate::components::PageHeader;
use crate::components::badges::{icono_tipo_cuenta, tag_tipo_cuenta};
use crate::format::formatear_dinero;
use crate::store::{AppStore, AppStoreEvent};

pub struct CuentasView {
    store: Entity<AppStore>,
    _subscription: Subscription,
}

impl CuentasView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_this, _store, _event: &AppStoreEvent, cx| {
            cx.notify();
        });
        Self {
            store,
            _subscription: subscription,
        }
    }
}

impl Render for CuentasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let cuentas = self.store.read(cx).cuentas().to_vec();
        let total = cuentas.len();
        let store_ref = self.store.clone();

        v_flex()
            .size_full()
            .gap_4()
            .child(
                PageHeader::new("Cuentas")
                    .subtitle(format!("{} cuentas registradas", total))
                    .action(
                        Button::new("cuentas-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_ref.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("cuentas-nueva")
                            .primary()
                            .icon(IconName::Plus)
                            .label("Nueva cuenta")
                            .disabled(true),
                    ),
            )
            .child(if cuentas.is_empty() {
                div()
                    .p_6()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Aún no hay cuentas registradas.")
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .gap_3()
                    .overflow_y_scrollbar()
                    .children(cuentas.into_iter().map(|cuenta| {
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .p_4()
                            .rounded(theme.radius_lg)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.secondary)
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .p_2()
                                            .rounded(theme.radius)
                                            .bg(theme.background)
                                            .border_1()
                                            .border_color(theme.border)
                                            .child(
                                                Icon::new(icono_tipo_cuenta(&cuenta.tipo))
                                                    .size_5()
                                                    .text_color(theme.foreground),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .gap_1()
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_base()
                                                            .font_semibold()
                                                            .text_color(theme.foreground)
                                                            .child(cuenta.nombre.clone()),
                                                    )
                                                    .child(tag_tipo_cuenta(&cuenta.tipo)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child(format!(
                                                        "ID #{} · Moneda {}",
                                                        cuenta.id, cuenta.moneda.codigo
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child(formatear_dinero(cuenta.saldo, &cuenta.moneda)),
                            )
                    }))
                    .into_any_element()
            })
    }
}
