mod formulario;

use gfp_config::FormatoNumero;
use gfp_dominio::entidades::Cuenta;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{icono_tipo_cuenta, tag_tipo_cuenta};
use crate::components::{ButtonEtiquetaExt, EmptyState, PageHeader, RowActions};
use crate::format::formatear_dinero;
use crate::store::{AppStore, AppStoreEvent};
use crate::views::movimientos::inversion::abrir_dialog_inversion;

use self::formulario::{abrir_dialog_cuenta, abrir_dialog_eliminar_cuenta};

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
        let store = self.store.read(cx);
        let cuentas = store.cuentas();
        let total = cuentas.len();
        let formato = store.formato_numero();
        let store_recargar = self.store.clone();
        let store_nueva = self.store.clone();

        let contenido = if cuentas.is_empty() {
            EmptyState::new(
                "Aún no hay cuentas registradas. Usa 'Nueva cuenta' para crear la primera.",
            )
            .into_any_element()
        } else {
            let store_lista = self.store.clone();
            v_flex()
                .flex_1()
                .gap_3()
                .overflow_y_scrollbar()
                .children(cuentas.iter().map(|cuenta| {
                    let puede_invertir = store.puede_operar_cuenta_inversion(cuenta);
                    render_tarjeta_cuenta(
                        store_lista.clone(),
                        cuenta,
                        formato,
                        puede_invertir,
                        cx,
                    )
                }))
                .into_any_element()
        };

        v_flex()
            .size_full()
            .gap_4()
            .child(
                PageHeader::new("Cuentas")
                    .subtitle(if total == 1 {
                        "1 cuenta registrada".into()
                    } else {
                        format!("{total} cuentas registradas")
                    })
                    .action(
                        Button::new("cuentas-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .etiqueta("Recargar")
                            .on_click(move |_, _, cx| {
                                store_recargar.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .action(
                        Button::new("cuentas-nueva")
                            .primary()
                            .icon(IconName::Plus)
                            .etiqueta("Nueva cuenta")
                            .on_click(move |_, window, cx| {
                                abrir_dialog_cuenta(store_nueva.clone(), None, window, cx);
                            }),
                    ),
            )
            .child(contenido)
    }
}

fn render_tarjeta_cuenta(
    store: Entity<AppStore>,
    cuenta: &Cuenta,
    formato: FormatoNumero,
    puede_invertir: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let cuenta_id = cuenta.id;
    let accion_inversion = cuenta.tipo.es_inversion().then(|| {
        let moneda_codigo = cuenta.moneda.codigo.clone();
        let store_invertir = store.clone();
        Button::new(("cta-invertir", cuenta_id.0 as usize))
            .debug_selector(move || format!("cta-invertir-{}", cuenta_id.0))
            .outline()
            .small()
            .icon(IconName::TrendingUp)
            .etiqueta("Invertir")
            .when(!puede_invertir, |b| {
                b.disabled(true).tooltip(format!(
                    "Registra una cuenta de Banco o Efectivo en {moneda_codigo} para aportar o retirar"
                ))
            })
            .when(puede_invertir, |b| b.tooltip("Aportar o retirar fondos"))
            .on_click(move |_, window, cx| {
                abrir_dialog_inversion(store_invertir.clone(), Some(cuenta_id), window, cx);
            })
    });
    let store_editar = store.clone();
    let store_eliminar = store;

    let icono = div()
        .p_2()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .child(
            Icon::new(icono_tipo_cuenta(&cuenta.tipo))
                .size_5()
                .text_color(theme.foreground),
        );

    let info = v_flex()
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
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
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
        );

    let saldo_y_acciones = h_flex()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .child(
            div()
                .text_lg()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(formatear_dinero(cuenta.saldo, &cuenta.moneda, formato)),
        )
        .when_some(accion_inversion, |el, btn| el.child(btn))
        .child(
            RowActions::new("cta", cuenta_id.0 as usize)
                .on_edit(move |window, cx| {
                    if let Some(actual) = store_editar.read(cx).cuenta(cuenta_id).cloned() {
                        abrir_dialog_cuenta(store_editar.clone(), Some(actual), window, cx);
                    }
                })
                .on_delete(move |window, cx| {
                    if let Some(actual) = store_eliminar.read(cx).cuenta(cuenta_id).cloned() {
                        abrir_dialog_eliminar_cuenta(store_eliminar.clone(), actual, window, cx);
                    }
                }),
        );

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
                .min_w_0()
                .overflow_hidden()
                .items_center()
                .gap_3()
                .child(icono)
                .child(info),
        )
        .child(saldo_y_acciones)
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_dominio::entidades::{NuevaCuenta, TipoCuenta};
    use gpui_kit::component::Root;
    use gpui_kit::{AppContext, TestAppContext, px, size};

    use super::CuentasView;
    use crate::test_support::{abrir_store_en_memoria, dibujar, pulsar};

    #[gpui_kit::test]
    fn cuentas_muestra_accion_invertir_solo_en_cuentas_de_inversion(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        let (banco_id, fondo_id) = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let banco = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Banco".into(),
                        tipo: TipoCuenta::Banco,
                        moneda: cop.clone(),
                        saldo: 500_000,
                    },
                    cx,
                )
                .unwrap();
            let fondo = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "ETF Global".into(),
                        tipo: TipoCuenta::Inversion,
                        moneda: cop,
                        saldo: 100_000,
                    },
                    cx,
                )
                .unwrap();
            (banco.id, fondo.id)
        });

        cx.update(gpui_kit::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|cx| CuentasView::new(store.clone(), cx));
            Root::new(vista, window, cx)
        });
        cx.simulate_resize(size(px(1000.), px(700.)));
        dibujar(cx);

        assert_eq!(banco_id.0, 1);
        assert_eq!(fondo_id.0, 2);
        assert!(cx.debug_bounds("cta-invertir-1").is_none());
        assert!(cx.debug_bounds("cta-invertir-2").is_some());

        // Pulsar "Invertir" en la tarjeta abre la ventana modal dedicada con el control Aportar/Retirar.
        pulsar(cx, "cta-invertir-2");
        let mut modal = crate::test_support::abrir_contexto_modal(cx, size(px(520.), px(520.)));
        assert!(modal.debug_bounds("inv-modo-aportar").is_some());
        assert!(modal.debug_bounds("inv-modo-retirar").is_some());

        // En Aportar: líquida (origen) a la izquierda, inversión a la derecha.
        let liq_aportar = modal.debug_bounds("inv-cuenta-liquida").unwrap();
        let inv_aportar = modal.debug_bounds("inv-cuenta-inversion").unwrap();
        assert!(liq_aportar.right() <= inv_aportar.left());

        // Al cambiar a Retirar se invierte el orden visual: inversión a la izquierda, líquida (destino) a la derecha.
        pulsar(&mut modal, "inv-modo-retirar");
        let inv_retirar = modal.debug_bounds("inv-cuenta-inversion").unwrap();
        let liq_retirar = modal.debug_bounds("inv-cuenta-liquida").unwrap();
        assert!(inv_retirar.right() <= liq_retirar.left());
    }
}
