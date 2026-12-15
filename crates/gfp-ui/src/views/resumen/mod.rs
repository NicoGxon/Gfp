mod presupuesto;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::components::{EmptyState, PageHeader, StatCard};
use crate::format::formatear_dinero;
use crate::store::{AppStore, AppStoreEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumenEvent {
    IrAPresupuesto,
}

pub struct ResumenView {
    store: Entity<AppStore>,
    _subscription: Subscription,
}

impl EventEmitter<ResumenEvent> for ResumenView {}

impl ResumenView {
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

impl Render for ResumenView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let store = self.store.read(cx);
        let totales = store.totales_por_moneda();
        let num_cuentas = store.cuentas().len();
        let num_movimientos = store.movimientos().len();
        let num_categorias = store.categorias().len();
        let num_monedas = store.monedas().len();
        let store_nuevo = self.store.clone();

        let recientes: Vec<_> = store
            .movimientos()
            .iter()
            .rev()
            .take(5)
            .map(|m| {
                (
                    m.fecha.format(store.formato_fecha().patron()).to_string(),
                    m.descripcion.clone(),
                    store.nombre_cuenta(m.cuenta_id),
                    store.categoria_movimiento(m),
                    m.transaccion.clone(),
                    m.estado.clone(),
                    formatear_dinero(m.monto.monto, &m.monto.moneda, store.formato_numero()),
                )
            })
            .collect();

        let store_ref = self.store.clone();

        v_flex()
            .size_full()
            .gap_6()
            .overflow_y_scrollbar()
            .child(
                PageHeader::new("Resumen")
                    .subtitle("Saldos actuales, presupuesto mensual y actividad reciente")
                    .action(
                        Button::new("resumen-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_ref.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .when(num_cuentas > 0, |header| {
                        header.action(
                            Button::new("resumen-nuevo")
                                .primary()
                                .icon(IconName::Plus)
                                .label("Nuevo movimiento")
                                .on_click(move |_, window, cx| {
                                    super::movimientos::formulario::abrir_dialog_movimiento(
                                        store_nuevo.clone(),
                                        None,
                                        window,
                                        cx,
                                    )
                                }),
                        )
                    }),
            )
            .child(
                v_flex()
                    .gap_3()
                    .child(div().text_base().font_semibold().child("Saldos por moneda"))
                    .child(if totales.is_empty() {
                        EmptyState::new("Para ver tus saldos, crea tu primera cuenta en Cuentas.")
                            .into_any_element()
                    } else {
                        h_flex()
                            .flex_wrap()
                            .gap_4()
                            .children(totales.into_iter().map(|(moneda, total)| {
                                StatCard::new(
                                    format!("Total {}", moneda.codigo),
                                    formatear_dinero(total, &moneda, store.formato_numero()),
                                )
                                .destacado()
                                .icon(IconName::Wallet)
                            }))
                            .into_any_element()
                    }),
            )
            .child(presupuesto::render_seccion_presupuesto(&self.store, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_4()
                    .child(
                        StatCard::new("Cuentas", num_cuentas.to_string())
                            .icon(IconName::Landmark)
                            .hint("Registradas"),
                    )
                    .child(
                        StatCard::new("Movimientos", num_movimientos.to_string())
                            .icon(IconName::ArrowLeftRight)
                            .hint("Histórico total"),
                    )
                    .child(
                        StatCard::new("Categorías", num_categorias.to_string())
                            .icon(IconName::Tags)
                            .hint("Entradas y salidas"),
                    )
                    .child(
                        StatCard::new("Monedas", num_monedas.to_string())
                            .icon(IconName::Coins)
                            .hint("Configuradas"),
                    ),
            )
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .child("Últimos movimientos"),
                    )
                    .child(if recientes.is_empty() {
                        EmptyState::new("No hay movimientos registrados todavía.")
                            .into_any_element()
                    } else {
                        v_flex()
                            .rounded(theme.radius_lg)
                            .border_1()
                            .border_color(theme.border)
                            .overflow_hidden()
                            .children(recientes.into_iter().enumerate().map(
                                |(idx, (fecha, desc, cuenta, cat, clasif, estado, monto))| {
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .justify_between()
                                        .gap_4()
                                        .px_4()
                                        .py_3()
                                        .when(idx > 0, |el| {
                                            el.border_t_1().border_color(theme.border)
                                        })
                                        .child(
                                            v_flex()
                                                .min_w_0()
                                                .flex_1()
                                                .overflow_hidden()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(theme.foreground)
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .child(if desc.is_empty() {
                                                            "(Sin descripción)".to_string()
                                                        } else {
                                                            desc
                                                        }),
                                                )
                                                .child(
                                                    h_flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .text_xs()
                                                        .text_color(theme.muted_foreground)
                                                        .child(
                                                            div()
                                                                .font_family(
                                                                    theme.mono_font_family.clone(),
                                                                )
                                                                .child(fecha),
                                                        )
                                                        .child(format!("· {} · {}", cuenta, cat)),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .flex_shrink_0()
                                                .child(tag_clasificacion(&clasif))
                                                .child(tag_estado(&estado))
                                                .child(
                                                    div()
                                                        .min_w(rems(10.5))
                                                        .text_right()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .font_family(theme.mono_font_family.clone())
                                                        .text_color(theme.foreground)
                                                        .child(monto),
                                                ),
                                        )
                                },
                            ))
                            .into_any_element()
                    }),
            )
    }
}
