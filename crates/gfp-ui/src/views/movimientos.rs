use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::PageHeader;
use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::format::formatear_dinero;
use crate::store::{AppStore, AppStoreEvent};

pub struct MovimientosView {
    store: Entity<AppStore>,
    _subscription: Subscription,
}

impl MovimientosView {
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

impl Render for MovimientosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let store = self.store.read(cx);

        let filas: Vec<_> = store
            .movimientos()
            .iter()
            .rev()
            .map(|m| {
                (
                    m.id,
                    m.fecha.to_string(),
                    m.descripcion.clone(),
                    store.nombre_cuenta(m.cuenta_id),
                    store.nombre_categoria(m.categoria_id),
                    m.transaccion.clone(),
                    m.estado.clone(),
                    formatear_dinero(m.monto.monto, &m.monto.moneda),
                )
            })
            .collect();

        let total = filas.len();
        let store_ref = self.store.clone();

        v_flex()
            .size_full()
            .gap_4()
            .child(
                PageHeader::new("Movimientos")
                    .subtitle(format!("{} registros encontrados", total))
                    .action(
                        Button::new("mov-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_ref.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("mov-transferir")
                            .outline()
                            .icon(IconName::ArrowLeftRight)
                            .label("Transferir")
                            .disabled(true),
                    )
                    .action(
                        Button::new("mov-nuevo")
                            .primary()
                            .icon(IconName::Plus)
                            .label("Nuevo movimiento")
                            .disabled(true),
                    ),
            )
            .child(if filas.is_empty() {
                div()
                    .p_6()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Aún no hay movimientos registrados en la base de datos.")
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .w_full()
                            .gap_3()
                            .px_4()
                            .py_2()
                            .bg(theme.secondary)
                            .border_b_1()
                            .border_color(theme.border)
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.muted_foreground)
                            .child(div().w(px(95.)).child("Fecha"))
                            .child(div().flex_1().child("Descripción"))
                            .child(div().w(px(140.)).child("Cuenta"))
                            .child(div().w(px(130.)).child("Categoría"))
                            .child(div().w(px(110.)).child("Tipo"))
                            .child(div().w(px(105.)).child("Estado"))
                            .child(div().w(px(130.)).text_right().child("Monto")),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .overflow_y_scrollbar()
                            .children(filas.into_iter().enumerate().map(
                                |(idx, (_id, fecha, desc, cuenta, cat, clasif, estado, monto))| {
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .gap_3()
                                        .px_4()
                                        .py_3()
                                        .text_sm()
                                        .when(idx > 0, |el| {
                                            el.border_t_1().border_color(theme.border)
                                        })
                                        .child(
                                            div()
                                                .w(px(95.))
                                                .text_color(theme.muted_foreground)
                                                .child(fecha),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .font_medium()
                                                .text_color(theme.foreground)
                                                .child(if desc.is_empty() {
                                                    "(Sin descripción)".to_string()
                                                } else {
                                                    desc
                                                }),
                                        )
                                        .child(
                                            div()
                                                .w(px(140.))
                                                .text_color(theme.foreground)
                                                .child(cuenta),
                                        )
                                        .child(
                                            div()
                                                .w(px(130.))
                                                .text_color(theme.muted_foreground)
                                                .child(cat),
                                        )
                                        .child(div().w(px(110.)).child(tag_clasificacion(&clasif)))
                                        .child(div().w(px(105.)).child(tag_estado(&estado)))
                                        .child(
                                            div()
                                                .w(px(130.))
                                                .text_right()
                                                .font_semibold()
                                                .text_color(theme.foreground)
                                                .child(monto),
                                        )
                                },
                            )),
                    )
                    .into_any_element()
            })
    }
}
