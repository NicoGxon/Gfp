mod formulario;

use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    DireccionFlujo, EstadoEjecucionPresupuesto, EstadoPartidaPresupuesto, Moneda, PeriodoMensual,
    Presupuesto, TotalesFlujoPresupuesto,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{
    barra_progreso_presupuesto, tag_estado_presupuesto, tag_flujo,
};
use crate::components::escala::{altura_maxima_menu, ancho_en_rems, rem_seguro};
use crate::components::form::{segmentos, toggle_button};
use crate::components::{EmptyState, PageHeader, RowActions, StatCard};
use crate::format::{
    formatear_diferencia_con_signo, formatear_dinero, formatear_periodo, formatear_porcentaje,
    periodo_actual,
};
use crate::store::{AppStore, AppStoreEvent};

use self::formulario::{
    abrir_dialog_copiar_mes, abrir_dialog_eliminar_presupuesto, abrir_dialog_presupuesto,
};

const ANCHO_PRESUPUESTADO: Rems = rems(9.5);
const ANCHO_REAL: Rems = rems(9.5);
const ANCHO_DIFERENCIA: Rems = rems(9.5);
const ANCHO_PROGRESO: Rems = rems(12.5);
const ANCHO_ACCIONES: Rems = rems(5.25);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FiltroFlujo {
    Todos,
    Gastos,
    Ingresos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ColumnasPresupuesto {
    diferencia: bool,
    progreso: bool,
}

impl ColumnasPresupuesto {
    fn desde_ancho(ancho: Pixels, rem: Pixels) -> Self {
        let rems_disponibles = ancho_en_rems(ancho, rem);
        Self {
            diferencia: rems_disponibles >= 58.0,
            progreso: rems_disponibles >= 68.0,
        }
    }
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

    #[allow(clippy::too_many_arguments)]
    fn render_seccion_flujo(
        &self,
        titulo: &'static str,
        flujo: DireccionFlujo,
        partidas: Vec<EstadoPartidaPresupuesto>,
        totales: &TotalesFlujoPresupuesto,
        moneda: &Moneda,
        formato: FormatoNumero,
        columnas: ColumnasPresupuesto,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let store = self.store.clone();
        let periodo = self.periodo;
        let moneda_clon = moneda.clone();
        let num_filas = partidas.len() + usize::from(totales.sin_categoria > 0);

        let subtotal_txt = if totales.presupuestado > 0 {
            format!(
                "{} / {}",
                formatear_dinero(totales.real, moneda, formato),
                formatear_dinero(totales.presupuestado, moneda, formato),
            )
        } else {
            format!("Real: {}", formatear_dinero(totales.real, moneda, formato))
        };

        let cabecera_tabla = h_flex()
            .w_full()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .bg(theme.secondary)
            .text_xs()
            .font_semibold()
            .text_color(theme.muted_foreground)
            .child(div().flex_1().min_w_0().child("Categoría"))
            .child(
                div()
                    .w(ANCHO_PRESUPUESTADO)
                    .flex_shrink_0()
                    .text_right()
                    .child("Presupuestado"),
            )
            .child(
                div()
                    .w(ANCHO_REAL)
                    .flex_shrink_0()
                    .text_right()
                    .child("Real"),
            )
            .when(columnas.diferencia, |el| {
                el.child(
                    div()
                        .w(ANCHO_DIFERENCIA)
                        .flex_shrink_0()
                        .text_right()
                        .child(match flujo {
                            DireccionFlujo::Salida => "Disponible",
                            DireccionFlujo::Entrada => "Diferencia",
                        }),
                )
            })
            .when(columnas.progreso, |el| {
                el.child(
                    div()
                        .w(ANCHO_PROGRESO)
                        .flex_shrink_0()
                        .child("Ejecución"),
                )
            })
            .child(
                div()
                    .w(ANCHO_ACCIONES)
                    .flex_shrink_0()
                    .text_right()
                    .child("Acciones"),
            );

        let mut filas_elementos: Vec<AnyElement> = partidas
            .into_iter()
            .map(|partida| {
                render_fila_partida(
                    store.clone(),
                    periodo,
                    moneda_clon.clone(),
                    partida,
                    formato,
                    columnas,
                    cx,
                )
            })
            .collect();

        if totales.sin_categoria > 0 {
            filas_elementos.push(render_fila_sin_categoria(
                &flujo,
                totales.sin_categoria,
                moneda,
                formato,
                columnas,
                cx,
            ));
        }

        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_base().font_semibold().child(titulo))
                            .child(tag_flujo(&flujo))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("({})", num_filas)),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .font_family(theme.mono_font_family.clone())
                            .text_color(theme.muted_foreground)
                            .child(subtotal_txt),
                    ),
            )
            .child(
                v_flex()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .child(cabecera_tabla)
                    .children(filas_elementos),
            )
            .into_any_element()
    }
}

fn render_fila_partida(
    store: Entity<AppStore>,
    periodo: PeriodoMensual,
    moneda: Moneda,
    partida: EstadoPartidaPresupuesto,
    formato: FormatoNumero,
    columnas: ColumnasPresupuesto,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let estado = partida.estado();
    let porcentaje = partida.porcentaje_ejecucion();
    let diferencia = partida.diferencia();
    let flujo = partida.categoria.tipo.clone();

    let presupuestado_txt = if partida.tiene_presupuesto() {
        formatear_dinero(partida.presupuestado, &moneda, formato)
    } else {
        "—".to_string()
    };
    let real_txt = formatear_dinero(partida.real, &moneda, formato);
    let diferencia_txt = if partida.tiene_presupuesto() {
        formatear_diferencia_con_signo(diferencia, &moneda, formato)
    } else {
        "—".to_string()
    };
    let color_diferencia = if !partida.tiene_presupuesto() {
        theme.muted_foreground
    } else if diferencia < 0 {
        theme.danger
    } else if diferencia > 0 {
        theme.success
    } else {
        theme.foreground
    };

    let acciones = if let Some(pres_id) = partida.presupuesto_id {
        let presupuesto_editar = Presupuesto {
            id: pres_id,
            periodo,
            categoria_id: partida.categoria.id,
            monto: gfp_dominio::entidades::Dinero {
                monto: partida.presupuestado,
                moneda: moneda.clone(),
            },
        };
        let store_editar = store.clone();
        let store_eliminar = store.clone();
        let moneda_editar = moneda.clone();
        let nombre_eliminar = partida.categoria.nombre.clone();

        RowActions::new("pres", pres_id.0 as usize)
            .on_edit(move |window, cx| {
                abrir_dialog_presupuesto(
                    store_editar.clone(),
                    periodo,
                    moneda_editar.clone(),
                    Some(presupuesto_editar.clone()),
                    None,
                    window,
                    cx,
                );
            })
            .on_delete(move |window, cx| {
                abrir_dialog_eliminar_presupuesto(
                    store_eliminar.clone(),
                    pres_id,
                    nombre_eliminar.clone(),
                    periodo,
                    window,
                    cx,
                );
            })
            .into_any_element()
    } else {
        let cat_id = partida.categoria.id;
        let store_asignar = store.clone();
        let moneda_asignar = moneda.clone();
        Button::new(("pres-asignar-cat", cat_id.0 as usize))
            .outline()
            .xsmall()
            .label("Asignar")
            .on_click(move |_, window, cx| {
                abrir_dialog_presupuesto(
                    store_asignar.clone(),
                    periodo,
                    moneda_asignar.clone(),
                    None,
                    Some(cat_id),
                    window,
                    cx,
                );
            })
            .into_any_element()
    };

    h_flex()
        .w_full()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(theme.border)
        .hover(|el| el.bg(theme.secondary))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(partida.categoria.nombre.clone()),
                )
                .when(!columnas.progreso, |el| {
                    el.child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(tag_estado_presupuesto(estado, &flujo))
                            .when_some(porcentaje, |row, pct| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .child(formatear_porcentaje(pct)),
                                )
                            }),
                    )
                }),
        )
        .child(
            div()
                .w(ANCHO_PRESUPUESTADO)
                .flex_shrink_0()
                .text_right()
                .text_sm()
                .font_family(theme.mono_font_family.clone())
                .text_color(if partida.tiene_presupuesto() {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .child(presupuestado_txt),
        )
        .child(
            div()
                .w(ANCHO_REAL)
                .flex_shrink_0()
                .text_right()
                .text_sm()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(real_txt),
        )
        .when(columnas.diferencia, |el| {
            el.child(
                div()
                    .w(ANCHO_DIFERENCIA)
                    .flex_shrink_0()
                    .text_right()
                    .text_sm()
                    .font_family(theme.mono_font_family.clone())
                    .text_color(color_diferencia)
                    .child(diferencia_txt),
            )
        })
        .when(columnas.progreso, |el| {
            el.child(
                v_flex()
                    .w(ANCHO_PROGRESO)
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(tag_estado_presupuesto(estado, &flujo))
                            .when_some(porcentaje, |row, pct| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_color(theme.muted_foreground)
                                        .child(formatear_porcentaje(pct)),
                                )
                            }),
                    )
                    .when(partida.tiene_presupuesto(), |col| {
                        col.child(barra_progreso_presupuesto(porcentaje, estado, cx))
                    }),
            )
        })
        .child(
            h_flex()
                .w(ANCHO_ACCIONES)
                .flex_shrink_0()
                .justify_end()
                .child(acciones),
        )
        .into_any_element()
}

fn render_fila_sin_categoria(
    flujo: &DireccionFlujo,
    monto_real: i64,
    moneda: &Moneda,
    formato: FormatoNumero,
    columnas: ColumnasPresupuesto,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let estado = EstadoEjecucionPresupuesto::SinPresupuesto;

    h_flex()
        .w_full()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(theme.border)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.muted_foreground)
                        .child("Sin categoría"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Movimientos completados sin categoría asignada"),
                ),
        )
        .child(
            div()
                .w(ANCHO_PRESUPUESTADO)
                .flex_shrink_0()
                .text_right()
                .text_sm()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.muted_foreground)
                .child("—"),
        )
        .child(
            div()
                .w(ANCHO_REAL)
                .flex_shrink_0()
                .text_right()
                .text_sm()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(formatear_dinero(monto_real, moneda, formato)),
        )
        .when(columnas.diferencia, |el| {
            el.child(
                div()
                    .w(ANCHO_DIFERENCIA)
                    .flex_shrink_0()
                    .text_right()
                    .text_sm()
                    .font_family(theme.mono_font_family.clone())
                    .text_color(theme.muted_foreground)
                    .child("—"),
            )
        })
        .when(columnas.progreso, |el| {
            el.child(
                div()
                    .w(ANCHO_PROGRESO)
                    .flex_shrink_0()
                    .child(tag_estado_presupuesto(estado, flujo)),
            )
        })
        .child(div().w(ANCHO_ACCIONES).flex_shrink_0())
        .into_any_element()
}

fn hint_flujo(
    totales: &TotalesFlujoPresupuesto,
    flujo: &DireccionFlujo,
    moneda: &Moneda,
    formato: FormatoNumero,
) -> String {
    if totales.presupuestado <= 0 {
        return match flujo {
            DireccionFlujo::Salida => "Sin presupuesto de gastos este mes".to_string(),
            DireccionFlujo::Entrada => "Sin presupuesto de ingresos este mes".to_string(),
        };
    }

    let pres = formatear_dinero(totales.presupuestado, moneda, formato);
    let pct = totales
        .porcentaje_ejecucion()
        .map(formatear_porcentaje)
        .unwrap_or_else(|| "0 %".to_string());
    let dif = totales.diferencia(flujo);
    let detalle_dif = match flujo {
        DireccionFlujo::Salida => {
            if dif >= 0 {
                format!("Disponible: {}", formatear_dinero(dif, moneda, formato))
            } else {
                format!(
                    "Excedido: {}",
                    formatear_dinero(dif.saturating_abs(), moneda, formato)
                )
            }
        }
        DireccionFlujo::Entrada => {
            if dif >= 0 {
                format!("Sobre meta: {}", formatear_dinero(dif, moneda, formato))
            } else {
                format!(
                    "Faltante: {}",
                    formatear_dinero(dif.saturating_abs(), moneda, formato)
                )
            }
        }
    };

    format!("Meta: {} ({}) · {}", pres, pct, detalle_dif)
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

                let hint_gastos =
                    hint_flujo(&resumen.gastos, &DireccionFlujo::Salida, moneda, formato);
                let hint_ingresos =
                    hint_flujo(&resumen.ingresos, &DireccionFlujo::Entrada, moneda, formato);
                let hint_balance = format!(
                    "Proyectado: {} · Desviación: {}",
                    formatear_dinero(resumen.balance_presupuestado(), moneda, formato),
                    formatear_diferencia_con_signo(resumen.diferencia_balance(), moneda, formato),
                );

                let aviso_pendientes = (resumen.movimientos_pendientes_excluidos > 0).then(|| {
                    let n = resumen.movimientos_pendientes_excluidos;
                    if n == 1 {
                        "1 movimiento pendiente en este mes no se incluye en el real hasta completarse."
                            .to_string()
                    } else {
                        format!(
                            "{n} movimientos pendientes en este mes no se incluyen en el real hasta completarse."
                        )
                    }
                });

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
                        el.child(self.render_seccion_flujo(
                            "Gastos",
                            DireccionFlujo::Salida,
                            partidas_gastos,
                            &resumen.gastos,
                            moneda,
                            formato,
                            columnas,
                            cx,
                        ))
                    })
                    .when(mostrar_ingresos, |el| {
                        el.child(self.render_seccion_flujo(
                            "Ingresos",
                            DireccionFlujo::Entrada,
                            partidas_ingresos,
                            &resumen.ingresos,
                            moneda,
                            formato,
                            columnas,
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

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::ColumnasPresupuesto;

    #[test]
    fn columnas_presupuesto_se_adaptan_al_ancho_disponible() {
        let estrecha = ColumnasPresupuesto::desde_ancho(px(800.), px(16.));
        assert!(!estrecha.diferencia);
        assert!(!estrecha.progreso);

        let media = ColumnasPresupuesto::desde_ancho(px(960.), px(16.));
        assert!(media.diferencia);
        assert!(!media.progreso);

        let amplia = ColumnasPresupuesto::desde_ancho(px(1200.), px(16.));
        assert!(amplia.diferencia);
        assert!(amplia.progreso);

        // Con fuente grande (24px) en el mismo viewport de 1200px, las columnas secundarias se ocultan
        let fuente_grande = ColumnasPresupuesto::desde_ancho(px(1200.), px(24.));
        assert!(!fuente_grande.diferencia);
        assert!(!fuente_grande.progreso);
    }
}
