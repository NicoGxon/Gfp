use std::collections::HashSet;

use chrono::{Datelike, Days};
use gfp_config::FormatoFecha;
use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, DireccionFlujo, Movimiento, NaiveDate,
    PeriodoMensual,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::calendar::{Calendar, Date};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Selectable, Sizable, Size, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
use crate::components::escala::{altura_maxima_menu, limite_en_viewport, rem_seguro};
use crate::components::form::desplegable;
use crate::format::fecha_actual;

use super::MovimientosView;

/// Filtro multiselección de categorías para la tabla de movimientos.
/// Cuando está vacío no restringe ningún movimiento.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct FiltroCategorias {
    pub(super) categorias: HashSet<CategoriaId>,
    pub(super) sin_categoria: bool,
    pub(super) transferencias: bool,
}

impl FiltroCategorias {
    pub(super) fn esta_vacio(&self) -> bool {
        self.categorias.is_empty() && !self.sin_categoria && !self.transferencias
    }

    pub(super) fn cantidad(&self) -> usize {
        self.categorias.len() + usize::from(self.sin_categoria) + usize::from(self.transferencias)
    }

    pub(super) fn limpiar(&mut self) {
        self.categorias.clear();
        self.sin_categoria = false;
        self.transferencias = false;
    }

    pub(super) fn establecer_categoria(&mut self, id: CategoriaId, activa: bool) {
        if activa {
            self.categorias.insert(id);
        } else {
            self.categorias.remove(&id);
        }
    }

    pub(super) fn retener_existentes(&mut self, existe: impl Fn(CategoriaId) -> bool) {
        self.categorias.retain(|&id| existe(id));
    }

    pub(super) fn coincide(&self, movimiento: &Movimiento) -> bool {
        if self.esta_vacio() {
            return true;
        }
        if matches!(
            movimiento.transaccion,
            ClasificacionTransaccion::Transferencia
        ) {
            return self.transferencias;
        }
        match movimiento.categoria_id {
            Some(id) => self.categorias.contains(&id),
            None => self.sin_categoria,
        }
    }

    pub(super) fn etiqueta(&self, categorias: &[Categoria]) -> String {
        match self.cantidad() {
            0 => "Todas las categorías".into(),
            1 => {
                if self.sin_categoria {
                    return "Sin categoría".into();
                }
                if self.transferencias {
                    return "Entre cuentas".into();
                }
                self.categorias
                    .iter()
                    .next()
                    .and_then(|id| categorias.iter().find(|c| c.id == *id))
                    .map(|c| c.nombre.clone())
                    .unwrap_or_else(|| "1 categoría".into())
            }
            n => format!("{n} categorías"),
        }
    }

    pub(super) fn tooltip(&self, categorias: &[Categoria]) -> String {
        if self.esta_vacio() {
            return "Todas las categorías".into();
        }
        let mut nombres = Vec::with_capacity(self.cantidad());
        if self.sin_categoria {
            nombres.push("Sin categoría");
        }
        if self.transferencias {
            nombres.push("Entre cuentas");
        }
        for cat in categorias {
            if self.categorias.contains(&cat.id) {
                nombres.push(cat.nombre.as_str());
            }
        }
        if nombres.is_empty() {
            self.etiqueta(categorias)
        } else {
            nombres.join(", ")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AtajoFecha {
    Hoy,
    Ultimos7Dias,
    Ultimos30Dias,
    EsteMes,
    MesAnterior,
    EsteAnio,
}

impl AtajoFecha {
    pub(super) const TODOS: [AtajoFecha; 6] = [
        AtajoFecha::Hoy,
        AtajoFecha::Ultimos7Dias,
        AtajoFecha::Ultimos30Dias,
        AtajoFecha::EsteMes,
        AtajoFecha::MesAnterior,
        AtajoFecha::EsteAnio,
    ];

    pub(super) fn etiqueta(self) -> &'static str {
        match self {
            Self::Hoy => "Hoy",
            Self::Ultimos7Dias => "Últimos 7 días",
            Self::Ultimos30Dias => "Últimos 30 días",
            Self::EsteMes => "Este mes",
            Self::MesAnterior => "Mes anterior",
            Self::EsteAnio => "Este año",
        }
    }

    pub(super) fn debug_id(self) -> &'static str {
        match self {
            Self::Hoy => "filtro-fecha-atajo-hoy",
            Self::Ultimos7Dias => "filtro-fecha-atajo-7d",
            Self::Ultimos30Dias => "filtro-fecha-atajo-30d",
            Self::EsteMes => "filtro-fecha-atajo-mes",
            Self::MesAnterior => "filtro-fecha-atajo-mes-anterior",
            Self::EsteAnio => "filtro-fecha-atajo-anio",
        }
    }

    pub(super) fn rango(self, hoy: NaiveDate) -> (NaiveDate, NaiveDate) {
        let periodo_hoy = PeriodoMensual::desde_fecha(hoy);
        match self {
            Self::Hoy => (hoy, hoy),
            Self::Ultimos7Dias => (hoy.checked_sub_days(Days::new(6)).unwrap_or(hoy), hoy),
            Self::Ultimos30Dias => (hoy.checked_sub_days(Days::new(29)).unwrap_or(hoy), hoy),
            Self::EsteMes => rango_mes(periodo_hoy),
            Self::MesAnterior => rango_mes(periodo_hoy.mes_anterior()),
            Self::EsteAnio => (
                NaiveDate::from_ymd_opt(hoy.year(), 1, 1).unwrap_or(hoy),
                NaiveDate::from_ymd_opt(hoy.year(), 12, 31).unwrap_or(hoy),
            ),
        }
    }
}

fn rango_mes(periodo: PeriodoMensual) -> (NaiveDate, NaiveDate) {
    let inicio = NaiveDate::from_ymd_opt(periodo.anio(), u32::from(periodo.mes()), 1)
        .expect("período mensual válido");
    let siguiente = periodo.mes_siguiente();
    let fin = NaiveDate::from_ymd_opt(siguiente.anio(), u32::from(siguiente.mes()), 1)
        .and_then(|d| d.pred_opt())
        .unwrap_or(inicio);
    (inicio, fin)
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct FiltroFechas {
    pub(super) desde: Option<NaiveDate>,
    pub(super) hasta: Option<NaiveDate>,
    pub(super) atajo: Option<AtajoFecha>,
}

impl FiltroFechas {
    pub(super) fn esta_vacio(&self) -> bool {
        self.desde.is_none() && self.hasta.is_none()
    }

    pub(super) fn limpiar(&mut self) {
        self.desde = None;
        self.hasta = None;
        self.atajo = None;
    }

    pub(super) fn aplicar_atajo(&mut self, atajo: AtajoFecha, hoy: NaiveDate) {
        let (desde, hasta) = atajo.rango(hoy);
        self.desde = Some(desde);
        self.hasta = Some(hasta);
        self.atajo = Some(atajo);
    }

    pub(super) fn aplicar_rango(&mut self, desde: Option<NaiveDate>, hasta: Option<NaiveDate>) {
        let (desde, hasta) = match (desde, hasta) {
            (Some(d), Some(h)) if d > h => (Some(h), Some(d)),
            par => par,
        };
        self.desde = desde;
        self.hasta = hasta;
        self.atajo = None;
    }

    pub(super) fn coincide(&self, fecha: NaiveDate) -> bool {
        self.desde.is_none_or(|d| fecha >= d) && self.hasta.is_none_or(|h| fecha <= h)
    }

    pub(super) fn etiqueta(&self, formato: FormatoFecha) -> String {
        if let Some(atajo) = self.atajo {
            return atajo.etiqueta().into();
        }
        self.etiqueta_rango(formato)
    }

    pub(super) fn etiqueta_rango(&self, formato: FormatoFecha) -> String {
        let patron = formato.patron();
        match (self.desde, self.hasta) {
            (Some(d), Some(h)) if d == h => d.format(patron).to_string(),
            (Some(d), Some(h)) => format!("{} – {}", d.format(patron), h.format(patron)),
            (Some(d), None) => format!("Desde {}", d.format(patron)),
            (None, Some(h)) => format!("Hasta {}", h.format(patron)),
            (None, None) => "Todas las fechas".into(),
        }
    }

    pub(super) fn como_calendar_date(&self) -> Date {
        Date::Range(
            self.desde.and_then(naive_a_jiff),
            self.hasta.and_then(naive_a_jiff),
        )
    }
}

pub(super) fn naive_a_jiff(fecha: NaiveDate) -> Option<jiff::civil::Date> {
    jiff::civil::Date::new(
        i16::try_from(fecha.year()).ok()?,
        i8::try_from(fecha.month()).ok()?,
        i8::try_from(fecha.day()).ok()?,
    )
    .ok()
}

pub(super) fn jiff_a_naive(fecha: jiff::civil::Date) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(
        i32::from(fecha.year()),
        u32::try_from(fecha.month()).ok()?,
        u32::try_from(fecha.day()).ok()?,
    )
}

pub(super) fn render(vista: &MovimientosView, cx: &Context<MovimientosView>) -> impl IntoElement {
    let store = vista.store.read(cx);
    let opciones_cuenta = std::iter::once((None, "Todas las cuentas".into()))
        .chain(
            store
                .cuentas()
                .iter()
                .filter(|c| {
                    vista
                        .filtro_mes
                        .as_ref()
                        .is_none_or(|f| c.moneda.codigo == f.mes.codigo_moneda)
                })
                .map(|c| (Some(c.id), format!("{} ({})", c.nombre, c.moneda.codigo))),
        )
        .collect();

    let cuentas = div().w(rems(16.25)).max_w_full().child(desplegable(
        "filtro-cuenta",
        opciones_cuenta,
        vista.filtro_cuenta,
        |this: &mut MovimientosView, id| this.filtro_cuenta = id,
        cx,
    ));

    let categorias = render_popover_categorias(vista, cx);
    let fechas = render_popover_fechas(vista, cx);
    let tiene_filtros_manuales = vista.tiene_filtros_manuales();

    h_flex()
        .flex_wrap()
        .items_center()
        .gap_3()
        .child(cuentas)
        .child(categorias)
        .child(fechas)
        .when(tiene_filtros_manuales, |el| {
            el.child(
                Button::new("mov-limpiar-filtros")
                    .debug_selector(|| "mov-limpiar-filtros".into())
                    .ghost()
                    .small()
                    .etiqueta("Limpiar filtros")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.limpiar_filtros_manuales(window, cx);
                    })),
            )
        })
        .when_some(vista.filtro_mes.as_ref(), |el, filtro| {
            let etiqueta = if filtro.solo_pendientes {
                format!("Pendientes · {}", filtro.mes.etiqueta())
            } else {
                filtro.mes.etiqueta()
            };
            el.child(div().text_sm().child(etiqueta)).child(
                Button::new("mov-quitar-filtro-mes")
                    .debug_selector(|| "mov-quitar-filtro-mes".into())
                    .outline()
                    .etiqueta("Quitar filtro")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filtro_mes = None;
                        cx.notify();
                    })),
            )
        })
}

fn render_popover_categorias(
    vista: &MovimientosView,
    cx: &Context<MovimientosView>,
) -> impl IntoElement {
    let store = vista.store.read(cx);
    let etiqueta = vista.filtro_categorias.etiqueta(store.categorias());
    let tooltip = vista.filtro_categorias.tooltip(store.categorias());
    let vista_weak = cx.weak_entity();

    div().w(rems(14.5)).max_w_full().child(
        Popover::new("popover-filtro-categorias")
            .anchor(Anchor::TopLeft)
            .open(vista.popover_categorias_abierto)
            .on_open_change(cx.listener(|this, abierto: &bool, _, cx| {
                this.popover_categorias_abierto = *abierto;
                if *abierto {
                    this.popover_fechas_abierto = false;
                }
                cx.notify();
            }))
            .trigger(
                Button::new("filtro-categorias")
                    .debug_selector(|| "filtro-categorias".into())
                    .outline()
                    .w_full()
                    .tooltip(tooltip)
                    .etiqueta(etiqueta)
                    .dropdown_caret(true),
            )
            .content(move |_, window, cx| {
                let Some(vista_entity) = vista_weak.upgrade() else {
                    return div().into_any_element();
                };
                let (filtro, categorias) = {
                    let v = vista_entity.read(cx);
                    let cats = v.store.read(cx).categorias().to_vec();
                    (v.filtro_categorias.clone(), cats)
                };
                let gastos: Vec<Categoria> = categorias
                    .iter()
                    .filter(|c| c.tipo == DireccionFlujo::Salida)
                    .cloned()
                    .collect();
                let ingresos: Vec<Categoria> = categorias
                    .iter()
                    .filter(|c| c.tipo == DireccionFlujo::Entrada)
                    .cloned()
                    .collect();

                let rem = rem_seguro(window.rem_size());
                let disponible = (window.viewport_size().width - px(32.)).max(px(1.));
                let ancho = rems(16.5).to_pixels(rem).min(disponible);
                let max_h = altura_maxima_menu(window, rems(20.));
                let theme = cx.theme();
                let vista_limpiar = vista_weak.clone();
                let vista_sin_cat = vista_weak.clone();
                let vista_transf = vista_weak.clone();

                v_flex()
                    .w(ancho)
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(theme.muted_foreground)
                                    .child("Categorías"),
                            )
                            .when(!filtro.esta_vacio(), |el| {
                                el.child(
                                    Button::new("filtro-cat-limpiar")
                                        .debug_selector(|| "filtro-cat-limpiar".into())
                                        .ghost()
                                        .xsmall()
                                        .etiqueta_con_tamano("Limpiar", Size::XSmall)
                                        .on_click(move |_, _, cx| {
                                            let _ = vista_limpiar.update(cx, |this, cx| {
                                                this.filtro_categorias.limpiar();
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    )
                    .child(
                        v_flex()
                            .max_h(max_h)
                            .overflow_y_scrollbar()
                            .gap_1()
                            .child(opcion_checkbox(
                                "filtro-cat-sin-categoria",
                                "filtro-cat-sin-categoria",
                                "Sin categoría",
                                filtro.sin_categoria,
                                move |activa, cx| {
                                    let _ = vista_sin_cat.update(cx, |this, cx| {
                                        this.filtro_categorias.sin_categoria = activa;
                                        cx.notify();
                                    });
                                },
                                cx,
                            ))
                            .child(opcion_checkbox(
                                "filtro-cat-transferencias",
                                "filtro-cat-transferencias",
                                "Entre cuentas",
                                filtro.transferencias,
                                move |activa, cx| {
                                    let _ = vista_transf.update(cx, |this, cx| {
                                        this.filtro_categorias.transferencias = activa;
                                        cx.notify();
                                    });
                                },
                                cx,
                            ))
                            .when(!gastos.is_empty(), |el| {
                                el.child(separador_grupo("Gastos", cx)).children(
                                    gastos.into_iter().map(|cat| {
                                        let vista_cat = vista_weak.clone();
                                        let id = cat.id;
                                        let activa = filtro.categorias.contains(&id);
                                        opcion_checkbox(
                                            ("filtro-cat-item", id.0 as usize),
                                            format!("filtro-cat-{}", id.0),
                                            cat.nombre,
                                            activa,
                                            move |checked, cx| {
                                                let _ = vista_cat.update(cx, |this, cx| {
                                                    this.filtro_categorias
                                                        .establecer_categoria(id, checked);
                                                    cx.notify();
                                                });
                                            },
                                            cx,
                                        )
                                    }),
                                )
                            })
                            .when(!ingresos.is_empty(), |el| {
                                el.child(separador_grupo("Ingresos", cx)).children(
                                    ingresos.into_iter().map(|cat| {
                                        let vista_cat = vista_weak.clone();
                                        let id = cat.id;
                                        let activa = filtro.categorias.contains(&id);
                                        opcion_checkbox(
                                            ("filtro-cat-item", id.0 as usize),
                                            format!("filtro-cat-{}", id.0),
                                            cat.nombre,
                                            activa,
                                            move |checked, cx| {
                                                let _ = vista_cat.update(cx, |this, cx| {
                                                    this.filtro_categorias
                                                        .establecer_categoria(id, checked);
                                                    cx.notify();
                                                });
                                            },
                                            cx,
                                        )
                                    }),
                                )
                            }),
                    )
                    .into_any_element()
            }),
    )
}

fn separador_grupo(titulo: &'static str, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .pt_1()
        .gap_1()
        .child(div().w_full().h(px(1.)).bg(theme.border))
        .child(
            div()
                .px_1()
                .pt_0p5()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child(titulo),
        )
}

fn opcion_checkbox(
    id: impl Into<ElementId>,
    debug_selector: impl Into<String>,
    etiqueta: impl Into<SharedString>,
    seleccionada: bool,
    on_toggle: impl Fn(bool, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let selector = debug_selector.into();
    let etiqueta: SharedString = etiqueta.into();
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .px_1()
        .py_0p5()
        .rounded(theme.radius)
        .hover(|s| s.bg(theme.secondary))
        .child(
            Checkbox::new(id)
                .debug_selector(move || selector.clone())
                .w_full()
                .checked(seleccionada)
                .label(etiqueta)
                .on_click(move |checked, _, cx| {
                    on_toggle(*checked, cx);
                }),
        )
}

fn render_popover_fechas(
    vista: &MovimientosView,
    cx: &Context<MovimientosView>,
) -> impl IntoElement {
    let formato = vista.store.read(cx).formato_fecha();
    let etiqueta = vista.filtro_fechas.etiqueta(formato);
    let tooltip = vista.filtro_fechas.etiqueta_rango(formato);
    let vista_weak = cx.weak_entity();

    div().w(rems(16.25)).max_w_full().child(
        Popover::new("popover-filtro-fechas")
            .anchor(Anchor::TopLeft)
            .open(vista.popover_fechas_abierto)
            .on_open_change(cx.listener(|this, abierto: &bool, window, cx| {
                this.popover_fechas_abierto = *abierto;
                if *abierto {
                    this.popover_categorias_abierto = false;
                    this.sincronizar_calendario_fechas(window, cx);
                }
                cx.notify();
            }))
            .trigger(
                Button::new("filtro-fechas")
                    .debug_selector(|| "filtro-fechas".into())
                    .outline()
                    .w_full()
                    .icon(IconName::Calendar)
                    .tooltip(tooltip)
                    .etiqueta(etiqueta)
                    .dropdown_caret(true),
            )
            .content(move |_, window, cx| {
                let Some(vista_entity) = vista_weak.upgrade() else {
                    return div().into_any_element();
                };
                let (filtro, formato, calendario) = {
                    let v = vista_entity.read(cx);
                    (
                        v.filtro_fechas.clone(),
                        v.store.read(cx).formato_fecha(),
                        v.calendario_fechas.clone(),
                    )
                };

                let rem = rem_seguro(window.rem_size());
                let disponible = (window.viewport_size().width - px(32.)).max(px(1.));
                let horizontal = disponible >= rems(28.).to_pixels(rem);
                let limite_cal = limite_en_viewport(disponible, 1.0, px(220.)).max(px(1.));
                let ancho_cal = rems(16.).to_pixels(rem).min(limite_cal);
                let theme = cx.theme();

                let vista_todas = vista_weak.clone();
                let mut atajos = if horizontal {
                    v_flex().w(rems(9.5)).flex_shrink_0().gap_1()
                } else {
                    h_flex().w(ancho_cal).flex_wrap().gap_1()
                };

                atajos = atajos.child(
                    Button::new("filtro-fecha-todas")
                        .debug_selector(|| "filtro-fecha-todas".into())
                        .ghost()
                        .small()
                        .when(horizontal, |b| b.w_full())
                        .selected(filtro.esta_vacio())
                        .etiqueta("Todas las fechas")
                        .on_click(move |_, window, cx| {
                            let _ = vista_todas.update(cx, |this, cx| {
                                this.limpiar_filtro_fechas(window, cx);
                                this.popover_fechas_abierto = false;
                                cx.notify();
                            });
                        }),
                );

                for atajo in AtajoFecha::TODOS {
                    let vista_atajo = vista_weak.clone();
                    atajos = atajos.child(
                        Button::new(atajo.debug_id())
                            .debug_selector(move || atajo.debug_id().into())
                            .ghost()
                            .small()
                            .when(horizontal, |b| b.w_full())
                            .selected(filtro.atajo == Some(atajo))
                            .etiqueta(atajo.etiqueta())
                            .on_click(move |_, window, cx| {
                                let _ = vista_atajo.update(cx, |this, cx| {
                                    this.aplicar_atajo_fecha(atajo, fecha_actual(), window, cx);
                                });
                            }),
                    );
                }

                let ayuda_rango = match (filtro.desde, filtro.hasta) {
                    (None, None) => "Elige inicio y fin en el calendario".to_string(),
                    (Some(_), None) => {
                        format!(
                            "{} · Elige fecha de fin",
                            filtro.etiqueta_rango(formato)
                        )
                    }
                    _ => filtro.etiqueta_rango(formato),
                };

                let vista_limpiar = vista_weak.clone();
                let bloque_calendario = v_flex()
                    .gap_2()
                    .when_some(calendario, |el, cal| {
                        el.child(
                            Calendar::new(&cal)
                                .border_0()
                                .rounded_none()
                                .p_0()
                                .w(ancho_cal),
                        )
                    })
                    .child(
                        h_flex()
                            .w(ancho_cal)
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .pt_1()
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(ayuda_rango),
                            )
                            .when(!filtro.esta_vacio(), |el| {
                                el.child(
                                    Button::new("filtro-fecha-limpiar")
                                        .debug_selector(|| "filtro-fecha-limpiar".into())
                                        .ghost()
                                        .xsmall()
                                        .etiqueta_con_tamano("Limpiar", Size::XSmall)
                                        .on_click(move |_, window, cx| {
                                            let _ = vista_limpiar.update(cx, |this, cx| {
                                                this.limpiar_filtro_fechas(window, cx);
                                                this.popover_fechas_abierto = false;
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    );

                if horizontal {
                    h_flex()
                        .items_start()
                        .gap_3()
                        .child(atajos)
                        .child(div().w(px(1.)).self_stretch().bg(theme.border))
                        .child(bloque_calendario)
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_2()
                        .child(atajos)
                        .child(div().w_full().h(px(1.)).bg(theme.border))
                        .child(bloque_calendario)
                        .into_any_element()
                }
            }),
    )
}

#[cfg(test)]
mod tests {
    use gfp_config::FormatoFecha;
    use gfp_dominio::entidades::{
        Categoria, CategoriaId, ClasificacionTransaccion, CuentaId, Dinero, DireccionFlujo,
        EstadoTransaccion, Moneda, Movimiento, MovimientoId, NaiveDate,
    };

    use super::{AtajoFecha, FiltroCategorias, FiltroFechas, jiff_a_naive, naive_a_jiff};

    fn mov_prueba(
        fecha: NaiveDate,
        transaccion: ClasificacionTransaccion,
        categoria_id: Option<CategoriaId>,
    ) -> Movimiento {
        Movimiento {
            id: MovimientoId(1),
            fecha,
            monto: Dinero {
                monto: 1000,
                moneda: Moneda {
                    codigo: "COP".into(),
                    decimales: 0,
                },
            },
            cuenta_id: CuentaId(1),
            categoria_id,
            transaccion,
            tipo: DireccionFlujo::Salida,
            descripcion: String::new(),
            estado: EstadoTransaccion::Completado,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales: None,
        }
    }

    #[test]
    fn filtro_categorias_soporta_multiseleccion_sin_categoria_y_transferencias() {
        let fecha = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        let cats = vec![
            Categoria {
                id: CategoriaId(1),
                nombre: "Alimentación".into(),
                tipo: DireccionFlujo::Salida,
            },
            Categoria {
                id: CategoriaId(2),
                nombre: "Transporte".into(),
                tipo: DireccionFlujo::Salida,
            },
            Categoria {
                id: CategoriaId(3),
                nombre: "Salario".into(),
                tipo: DireccionFlujo::Entrada,
            },
        ];

        let m_comida = mov_prueba(fecha, ClasificacionTransaccion::Gasto, Some(CategoriaId(1)));
        let m_transp = mov_prueba(fecha, ClasificacionTransaccion::Gasto, Some(CategoriaId(2)));
        let m_sin_cat = mov_prueba(fecha, ClasificacionTransaccion::Gasto, None);
        let m_transf = mov_prueba(fecha, ClasificacionTransaccion::Transferencia, None);

        let mut filtro = FiltroCategorias::default();
        assert!(filtro.esta_vacio());
        assert_eq!(filtro.etiqueta(&cats), "Todas las categorías");
        assert!(filtro.coincide(&m_comida));
        assert!(filtro.coincide(&m_sin_cat));
        assert!(filtro.coincide(&m_transf));

        // Seleccionar una categoría
        filtro.establecer_categoria(CategoriaId(1), true);
        assert_eq!(filtro.etiqueta(&cats), "Alimentación");
        assert!(filtro.coincide(&m_comida));
        assert!(!filtro.coincide(&m_transp));
        assert!(!filtro.coincide(&m_sin_cat));
        assert!(!filtro.coincide(&m_transf));

        // Añadir una segunda categoría y «Sin categoría»
        filtro.establecer_categoria(CategoriaId(2), true);
        filtro.sin_categoria = true;
        assert_eq!(filtro.etiqueta(&cats), "3 categorías");
        assert_eq!(
            filtro.tooltip(&cats),
            "Sin categoría, Alimentación, Transporte"
        );
        assert!(filtro.coincide(&m_comida));
        assert!(filtro.coincide(&m_transp));
        assert!(filtro.coincide(&m_sin_cat));
        assert!(!filtro.coincide(&m_transf));

        // «Sin categoría» no coincide con transferencias y viceversa
        filtro.limpiar();
        filtro.transferencias = true;
        assert_eq!(filtro.etiqueta(&cats), "Entre cuentas");
        assert!(!filtro.coincide(&m_sin_cat));
        assert!(filtro.coincide(&m_transf));

        // Retener existentes descarta categorías eliminadas
        filtro.establecer_categoria(CategoriaId(1), true);
        filtro.establecer_categoria(CategoriaId(99), true);
        filtro.retener_existentes(|id| id == CategoriaId(1));
        assert!(filtro.categorias.contains(&CategoriaId(1)));
        assert!(!filtro.categorias.contains(&CategoriaId(99)));
    }

    #[test]
    fn filtro_fechas_calcula_atajos_normaliza_rangos_y_respeta_formato() {
        let hoy = NaiveDate::from_ymd_opt(2024, 3, 15).unwrap(); // 2024 es bisiesto

        assert_eq!(
            AtajoFecha::Hoy.rango(hoy),
            (hoy, hoy)
        );
        assert_eq!(
            AtajoFecha::Ultimos7Dias.rango(hoy),
            (NaiveDate::from_ymd_opt(2024, 3, 9).unwrap(), hoy)
        );
        assert_eq!(
            AtajoFecha::Ultimos30Dias.rango(hoy),
            (NaiveDate::from_ymd_opt(2024, 2, 15).unwrap(), hoy)
        );
        assert_eq!(
            AtajoFecha::EsteMes.rango(hoy),
            (
                NaiveDate::from_ymd_opt(2024, 3, 1).unwrap(),
                NaiveDate::from_ymd_opt(2024, 3, 31).unwrap()
            )
        );
        assert_eq!(
            AtajoFecha::MesAnterior.rango(hoy),
            (
                NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
                NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
            )
        );
        assert_eq!(
            AtajoFecha::EsteAnio.rango(hoy),
            (
                NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
                NaiveDate::from_ymd_opt(2024, 12, 31).unwrap()
            )
        );

        let mut filtro = FiltroFechas::default();
        assert_eq!(filtro.etiqueta(FormatoFecha::Iso), "Todas las fechas");

        filtro.aplicar_atajo(AtajoFecha::MesAnterior, hoy);
        assert_eq!(filtro.etiqueta(FormatoFecha::Latam), "Mes anterior");
        assert_eq!(
            filtro.etiqueta_rango(FormatoFecha::Latam),
            "01/02/2024 – 29/02/2024"
        );
        assert!(filtro.coincide(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()));
        assert!(!filtro.coincide(NaiveDate::from_ymd_opt(2024, 3, 1).unwrap()));

        // Rango invertido se normaliza y limpia el atajo
        let f1 = NaiveDate::from_ymd_opt(2024, 3, 20).unwrap();
        let f2 = NaiveDate::from_ymd_opt(2024, 3, 5).unwrap();
        filtro.aplicar_rango(Some(f1), Some(f2));
        assert_eq!(filtro.atajo, None);
        assert_eq!(filtro.desde, Some(f2));
        assert_eq!(filtro.hasta, Some(f1));
        assert_eq!(
            filtro.etiqueta(FormatoFecha::Iso),
            "2024-03-05 – 2024-03-20"
        );
        assert_eq!(
            filtro.etiqueta(FormatoFecha::Usa),
            "03/05/2024 – 03/20/2024"
        );

        // Día único
        filtro.aplicar_rango(Some(f1), Some(f1));
        assert_eq!(filtro.etiqueta(FormatoFecha::Iso), "2024-03-20");

        // Rango abierto desde una fecha
        filtro.aplicar_rango(Some(f1), None);
        assert_eq!(filtro.etiqueta(FormatoFecha::Latam), "Desde 20/03/2024");
        assert!(filtro.coincide(f1));
        assert!(!filtro.coincide(f2));

        // Conversión ida y vuelta NaiveDate <-> jiff::civil::Date
        let bisiesto = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        assert_eq!(naive_a_jiff(bisiesto).and_then(jiff_a_naive), Some(bisiesto));
    }
}
