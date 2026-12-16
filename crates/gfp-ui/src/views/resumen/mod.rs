mod graficos;
mod indicadores;
mod presupuesto;

use chrono::Local;
use gfp_dominio::entidades::PeriodoMensual;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{tag_clasificacion, tag_estado};
use crate::components::filtros::{selector_moneda, selector_periodo};
use crate::components::form::error_banner;
use crate::components::{EmptyState, PageHeader};
use crate::format::{formatear_dinero, periodo_actual};
use crate::store::{AppStore, AppStoreEvent};

use super::FiltroMensual;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumenEvent {
    IrAPresupuesto(FiltroMensual),
    IrAPendientes(FiltroMensual),
}

pub struct ResumenView {
    store: Entity<AppStore>,
    periodo: PeriodoMensual,
    moneda_codigo: Option<String>,
    _subscription: Subscription,
}

impl EventEmitter<ResumenEvent> for ResumenView {}

impl ResumenView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription =
            cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
                if *event == AppStoreEvent::BaseDatosCambiada {
                    this.periodo = periodo_actual();
                    this.moneda_codigo = None;
                } else if this.moneda_codigo.as_deref().is_some_and(|codigo| {
                    !store.read(cx).monedas().iter().any(|m| m.codigo == codigo)
                }) {
                    this.moneda_codigo = None;
                }
                cx.notify();
            });
        Self {
            store,
            periodo: periodo_actual(),
            moneda_codigo: None,
            _subscription: subscription,
        }
    }
}

impl Render for ResumenView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let store_nuevo = self.store.clone();
        let store_ref = self.store.clone();

        let pagina = v_flex()
            .size_full()
            .gap_6()
            .pr_4()
            .overflow_y_scrollbar()
            .child(
                PageHeader::new("Resumen")
                    .subtitle("Saldos actuales e ingresos y gastos del mes")
                    .action(
                        Button::new("resumen-recargar")
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Recargar")
                            .on_click(move |_, _, cx| {
                                store_ref.update(cx, |s, cx| s.recargar(cx));
                            }),
                    )
                    .when(!store.cuentas().is_empty(), |header| {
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
            );

        let Some(moneda) = store.moneda_activa(self.moneda_codigo.as_deref()) else {
            return pagina.child(EmptyState::new(
                "Crea una moneda en Catálogos y luego una cuenta para ver tu resumen.",
            ));
        };
        let filtro_moneda = selector_moneda(
            store.monedas(),
            moneda,
            |this, codigo| this.moneda_codigo = Some(codigo),
            cx,
        );
        let situacion = v_flex().gap_3().child(
            encabezado("Situación actual").when_some(filtro_moneda, |el, filtro| el.child(filtro)),
        );
        let actividad = v_flex()
            .gap_3()
            .child(encabezado("Actividad mensual").child(selector_periodo(
                self.periodo,
                |this, periodo| this.periodo = periodo,
                cx,
            )));
        let hoy = Local::now().date_naive();
        let resumen = match store.resumen_financiero(self.periodo, hoy, moneda) {
            Ok(resumen) => resumen,
            Err(error) => {
                return pagina
                    .child(situacion)
                    .child(actividad.child(error_banner(error.to_string(), cx)));
            }
        };
        let formato = store.formato_numero();
        pagina
            .child(
                situacion
                    .when(store.cuentas().is_empty(), |el| {
                        el.child(EmptyState::new(
                            "Crea tu primera cuenta en Cuentas para registrar movimientos.",
                        ))
                    })
                    .child(indicadores::situacion(&resumen, formato)),
            )
            .child(actividad.child(indicadores::actividad(&resumen, formato, cx)))
            .child(graficos::render(&resumen, formato, cx))
            .child(presupuesto::render(store, &resumen, cx))
            .child(recientes(store, cx))
    }
}

fn panel(titulo: &'static str, subtitulo: String, base: Rems, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .debug_selector(move || titulo.into())
        .min_w_0()
        .flex_basis(base)
        .flex_grow(1.)
        .gap_3()
        .p_4()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            v_flex()
                .gap_1()
                .child(div().font_semibold().child(titulo))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(subtitulo),
                ),
        )
}

fn encabezado(titulo: &'static str) -> Div {
    h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_base().font_semibold().child(titulo))
}

fn recientes(store: &AppStore, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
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

    v_flex().child(
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .child("Últimos movimientos · Todas las fechas y monedas"),
            )
            .child(if recientes.is_empty() {
                EmptyState::new("No hay movimientos registrados todavía.").into_any_element()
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
                                .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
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
                                                        .font_family(theme.mono_font_family.clone())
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

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::ResumenView;
    use crate::format::periodo_actual;
    use crate::store::AppStore;
    use gfp_config::{Configuracion, DirectorioApp};
    use gpui_kit::{AppContext, Modifiers, TestAppContext, px, size};

    #[gpui_kit::test]
    fn resumen_muestra_tarjetas_y_navega_entre_meses(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = DirectorioApp::desde_raiz(tmp.path().to_owned()).unwrap();
        let config = Configuracion::cargar(&dir).unwrap();
        let store = AppStore::abrir(dir, config, ":memory:").unwrap();
        let store = cx.new(|_| store);
        store.update(cx, |s, cx| {
            s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_moneda("USD".into(), 2, cx).unwrap();
        });
        cx.update(gpui_kit::init);
        let (vista, cx) = cx.add_window_view(|_, cx| ResumenView::new(store, cx));
        cx.simulate_resize(size(px(1150.), px(980.)));
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let disponible = cx.debug_bounds("Disponible").unwrap();
        let patrimonio = cx.debug_bounds("Patrimonio neto").unwrap();
        assert_eq!(disponible.top(), patrimonio.top());
        assert!(disponible.right() <= patrimonio.left());
        let anterior = cx.debug_bounds("mes-anterior").unwrap();
        cx.simulate_click(anterior.center(), Modifiers::default());
        assert_eq!(
            vista.read_with(cx, |v, _| v.periodo),
            periodo_actual().mes_anterior()
        );
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let hoy = cx.debug_bounds("mes-actual").unwrap();
        cx.simulate_click(hoy.center(), Modifiers::default());
        assert_eq!(vista.read_with(cx, |v, _| v.periodo), periodo_actual());
        cx.simulate_resize(size(px(640.), px(980.)));
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let disponible = cx.debug_bounds("Disponible").unwrap();
        let patrimonio = cx.debug_bounds("Patrimonio neto").unwrap();
        assert!(disponible.bottom() <= patrimonio.top());
        assert!(patrimonio.right() <= px(640.));
    }
}
