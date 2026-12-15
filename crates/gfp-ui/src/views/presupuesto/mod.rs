mod formulario;
mod tabla;

use gfp_dominio::entidades::{
    DireccionFlujo, EstadoPartidaPresupuesto, Moneda, PeriodoMensual,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::escala::{altura_maxima_menu, rem_seguro};
use crate::components::form::{segmentos, toggle_button};
use crate::components::{EmptyState, PageHeader, StatCard};
use crate::format::{
    formatear_diferencia_con_signo, formatear_dinero, formatear_periodo,
    mensaje_pendientes_excluidos, periodo_actual, resumen_meta_flujo,
};
use crate::store::{AppStore, AppStoreEvent};

use self::formulario::{abrir_dialog_copiar_mes, abrir_dialog_presupuesto};
use self::tabla::{ColumnasPresupuesto, ContextoTablaPresupuesto, render_seccion_flujo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FiltroFlujo {
    Todos,
    Gastos,
    Ingresos,
}

pub struct PresupuestoView {
    store: Entity<AppStore>,
    periodo: PeriodoMensual,
    moneda_codigo: Option<String>,
    filtro_flujo: FiltroFlujo,
    _subscription: Subscription,
}

impl PresupuestoView {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |this, store, event: &AppStoreEvent, cx| {
            if *event == AppStoreEvent::BaseDatosCambiada
                || this.moneda_codigo.as_deref().is_some_and(|codigo| {
                    !store.read(cx).monedas().iter().any(|m| m.codigo == codigo)
                })
            {
                this.moneda_codigo = None;
            }
            cx.notify();
        });

        Self {
            store,
            periodo: periodo_actual(),
            moneda_codigo: None,
            filtro_flujo: FiltroFlujo::Todos,
            _subscription: subscription,
        }
    }

    fn moneda_activa(&self, cx: &App) -> Option<Moneda> {
        let store = self.store.read(cx);
        let monedas = store.monedas();
        if let Some(codigo) = self.moneda_codigo.as_deref()
            && let Some(m) = monedas.iter().find(|m| m.codigo == codigo)
        {
            return Some(m.clone());
        }
        if let Some(pref) = store
            .configuracion()
            .formato
            .moneda_predeterminada
            .as_deref()
            && let Some(m) = monedas.iter().find(|m| m.codigo == pref)
        {
            return Some(m.clone());
        }
        monedas.first().cloned()
    }

    fn render_selector_moneda(
        &self,
        moneda_activa: &Moneda,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let monedas: Vec<String> = self
            .store
            .read(cx)
            .monedas()
            .iter()
            .map(|m| m.codigo.clone())
            .collect();
        if monedas.len() <= 1 {
            return None;
        }

        let actual = moneda_activa.codigo.clone();
        let vista = cx.weak_entity();

        Some(
            Button::new("pres-filtro-moneda")
                .outline()
                .min_w(rems(7.25))
                .label(actual.clone())
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, window, _| {
                    let rem = rem_seguro(window.rem_size());
                    menu = menu
                        .min_w(rems(7.25).to_pixels(rem))
                        .max_h(altura_maxima_menu(window, rems(14.)))
                        .scrollable(true);
                    for codigo in &monedas {
                        let seleccionado = *codigo == actual;
                        let valor = codigo.clone();
                        let vista = vista.clone();
                        menu = menu.item(
                            PopupMenuItem::new(codigo.clone())
                                .checked(seleccionado)
                                .on_click(move |_, _, cx| {
                                    let _ = vista.update(cx, |this, cx| {
                                        this.moneda_codigo = Some(valor.clone());
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    menu
                })
                .into_any_element(),
        )
    }

    fn render_barra_contexto(
        &self,
        moneda_activa: Option<&Moneda>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let hoy = periodo_actual();
        let periodo_txt = formatear_periodo(self.periodo);
        let selector_moneda = moneda_activa.and_then(|m| self.render_selector_moneda(m, cx));

        let filtro = div().w(rems(16.5)).max_w_full().child(
            segmentos(cx)
                .child(
                    toggle_button(
                        "pres-filtro-todos",
                        "Todos",
                        None,
                        self.filtro_flujo == FiltroFlujo::Todos,
                        cx.listener(|this, _, _, cx| {
                            this.filtro_flujo = FiltroFlujo::Todos;
                            cx.notify();
                        }),
                    )
                    .flex_1(),
                )
                .child(
                    toggle_button(
                        "pres-filtro-gastos",
                        "Gastos",
                        None,
                        self.filtro_flujo == FiltroFlujo::Gastos,
                        cx.listener(|this, _, _, cx| {
                            this.filtro_flujo = FiltroFlujo::Gastos;
                            cx.notify();
                        }),
                    )
                    .flex_1(),
                )
                .child(
                    toggle_button(
                        "pres-filtro-ingresos",
                        "Ingresos",
                        None,
                        self.filtro_flujo == FiltroFlujo::Ingresos,
                        cx.listener(|this, _, _, cx| {
                            this.filtro_flujo = FiltroFlujo::Ingresos;
                            cx.notify();
                        }),
                    )
                    .flex_1(),
                ),
        );

        h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("pres-mes-anterior")
                            .outline()
                            .icon(IconName::ChevronLeft)
                            .tooltip("Mes anterior")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.periodo = this.periodo.mes_anterior();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .min_w(rems(10.5))
                            .text_center()
                            .text_sm()
                            .font_semibold()
                            .text_color(theme.foreground)
                            .child(periodo_txt),
                    )
                    .child(
                        Button::new("pres-mes-siguiente")
                            .outline()
                            .icon(IconName::ChevronRight)
                            .tooltip("Mes siguiente")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.periodo = this.periodo.mes_siguiente();
                                cx.notify();
                            })),
                    )
                    .when(self.periodo != hoy, |el| {
                        el.child(
                            Button::new("pres-mes-actual")
                                .ghost()
                                .small()
                                .label("Mes actual")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.periodo = hoy;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .when_some(selector_moneda, |el, sel| el.child(sel))
                    .child(filtro),
            )
    }
}

impl Render for PresupuestoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columnas =
            ColumnasPresupuesto::desde_ancho(window.viewport_size().width, window.rem_size());
        let theme = cx.theme();
        let moneda_activa = self.moneda_activa(cx);
        let formato = self.store.read(cx).formato_numero();
        let hay_categorias = !self.store.read(cx).categorias().is_empty();
        let periodo = self.periodo;
        let periodo_anterior = periodo.mes_anterior();
        let hay_mes_anterior = moneda_activa.as_ref().is_some_and(|m| {
            self.store
                .read(cx)
                .tiene_presupuestos_en_periodo(periodo_anterior, &m.codigo)
        });

        let store_recargar = self.store.clone();
        let store_copiar = self.store.clone();
        let store_asignar = self.store.clone();
        let moneda_para_copiar = moneda_activa.as_ref().map(|m| m.codigo.clone());
        let moneda_para_asignar = moneda_activa.clone();

        let header = PageHeader::new("Presupuesto")
            .subtitle(format!(
                "Planificación mensual por categoría · {}",
                formatear_periodo(periodo)
            ))
            .action(
                Button::new("pres-recargar")
                    .outline()
                    .icon(IconName::RefreshCw)
                    .label("Recargar")
                    .on_click(move |_, _, cx| {
                        store_recargar.update(cx, |s, cx| s.recargar(cx));
                    }),
            )
            .when(hay_mes_anterior, |h| {
                let codigo = moneda_para_copiar.clone().unwrap_or_default();
                h.action(
                    Button::new("pres-copiar-mes")
                        .outline()
                        .icon(IconName::Copy)
                        .label("Copiar mes anterior")
                        .on_click(move |_, window, cx| {
                            abrir_dialog_copiar_mes(
                                store_copiar.clone(),
                                periodo_anterior,
                                periodo,
                                codigo.clone(),
                                window,
                                cx,
                            );
                        }),
                )
            })
            .when(hay_categorias && moneda_para_asignar.is_some(), |h| {
                let moneda = moneda_para_asignar.clone().unwrap();
                h.action(
                    Button::new("pres-asignar")
                        .primary()
                        .icon(IconName::Plus)
                        .label("Asignar presupuesto")
                        .on_click(move |_, window, cx| {
                            abrir_dialog_presupuesto(
                                store_asignar.clone(),
                                periodo,
                                moneda.clone(),
                                None,
                                None,
                                window,
                                cx,
                            );
                        }),
                )
            });

        let contenido = if let Some(moneda) = moneda_activa.as_ref() {
            if !hay_categorias {
                EmptyState::new(
                    "Para crear un presupuesto mensual, primero registra tus categorías de ingresos y gastos en Catálogos.",
                )
                .into_any_element()
            } else {
                let resumen = self
                    .store
                    .read(cx)
                    .resumen_presupuesto_mensual(periodo, moneda);

                let partidas_gastos: Vec<EstadoPartidaPresupuesto> = resumen
                    .partidas_por_flujo(&DireccionFlujo::Salida)
                    .into_iter()
                    .cloned()
                    .collect();
                let partidas_ingresos: Vec<EstadoPartidaPresupuesto> = resumen
                    .partidas_por_flujo(&DireccionFlujo::Entrada)
                    .into_iter()
                    .cloned()
                    .collect();

                let mostrar_gastos =
                    matches!(self.filtro_flujo, FiltroFlujo::Todos | FiltroFlujo::Gastos)
                        && (!partidas_gastos.is_empty() || resumen.gastos.sin_categoria > 0);
                let mostrar_ingresos = matches!(
                    self.filtro_flujo,
                    FiltroFlujo::Todos | FiltroFlujo::Ingresos
                ) && (!partidas_ingresos.is_empty()
                    || resumen.ingresos.sin_categoria > 0);

                let hint_gastos = resumen_meta_flujo(
                    &resumen.gastos,
                    &DireccionFlujo::Salida,
                    moneda,
                    formato,
                    true,
                );
                let hint_ingresos = resumen_meta_flujo(
                    &resumen.ingresos,
                    &DireccionFlujo::Entrada,
                    moneda,
                    formato,
                    true,
                );
                let hint_balance = format!(
                    "Proyectado: {} · Desviación: {}",
                    formatear_dinero(resumen.balance_presupuestado(), moneda, formato),
                    formatear_diferencia_con_signo(resumen.diferencia_balance(), moneda, formato),
                );
                let aviso_pendientes =
                    mensaje_pendientes_excluidos(resumen.movimientos_pendientes_excluidos, false);

                let sin_partidas_visibles = !mostrar_gastos && !mostrar_ingresos;
                let mensaje_vacio = if hay_mes_anterior {
                    format!(
                        "No hay partidas ni movimientos completados en {} para {}. Usa «Asignar presupuesto» o «Copiar mes anterior».",
                        moneda.codigo,
                        formatear_periodo(periodo)
                    )
                } else {
                    format!(
                        "No hay partidas ni movimientos completados en {} para {}. Usa «Asignar presupuesto» para definir montos por categoría.",
                        moneda.codigo,
                        formatear_periodo(periodo)
                    )
                };

                let ctx_tabla = ContextoTablaPresupuesto {
                    store: self.store.clone(),
                    periodo,
                    moneda,
                    formato,
                    columnas,
                };

                v_flex()
                    .gap_6()
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_4()
                                    .child(
                                        StatCard::new(
                                            format!("Gastos reales ({})", moneda.codigo),
                                            formatear_dinero(resumen.gastos.real, moneda, formato),
                                        )
                                        .icon(IconName::ArrowUpRight)
                                        .hint(hint_gastos),
                                    )
                                    .child(
                                        StatCard::new(
                                            format!("Ingresos reales ({})", moneda.codigo),
                                            formatear_dinero(
                                                resumen.ingresos.real,
                                                moneda,
                                                formato,
                                            ),
                                        )
                                        .icon(IconName::ArrowDownLeft)
                                        .hint(hint_ingresos),
                                    )
                                    .child(
                                        StatCard::new(
                                            format!("Balance real ({})", moneda.codigo),
                                            formatear_dinero(
                                                resumen.balance_real(),
                                                moneda,
                                                formato,
                                            ),
                                        )
                                        .destacado()
                                        .icon(IconName::Scale)
                                        .hint(hint_balance),
                                    ),
                            )
                            .when_some(aviso_pendientes, |el, aviso| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(aviso),
                                )
                            }),
                    )
                    .when(sin_partidas_visibles, |el| {
                        el.child(EmptyState::new(mensaje_vacio))
                    })
                    .when(mostrar_gastos, |el| {
                        el.child(render_seccion_flujo(
                            &ctx_tabla,
                            "Gastos",
                            DireccionFlujo::Salida,
                            partidas_gastos,
                            &resumen.gastos,
                            cx,
                        ))
                    })
                    .when(mostrar_ingresos, |el| {
                        el.child(render_seccion_flujo(
                            &ctx_tabla,
                            "Ingresos",
                            DireccionFlujo::Entrada,
                            partidas_ingresos,
                            &resumen.ingresos,
                            cx,
                        ))
                    })
                    .into_any_element()
            }
        } else {
            EmptyState::new(
                "Para llevar un presupuesto mensual, primero crea al menos una moneda y tus categorías en Catálogos.",
            )
            .into_any_element()
        };

        v_flex()
            .size_full()
            .gap_6()
            .overflow_y_scrollbar()
            .child(header)
            .child(self.render_barra_contexto(moneda_activa.as_ref(), cx))
            .child(contenido)
    }
}
