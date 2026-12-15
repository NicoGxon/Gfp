use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    DireccionFlujo, EstadoEjecucionPresupuesto, EstadoPartidaPresupuesto,
    ResumenPresupuestoMensual, TotalesFlujoPresupuesto,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::{
    barra_progreso_presupuesto, tag_clasificacion, tag_estado, tag_estado_presupuesto,
};
use crate::components::{EmptyState, PageHeader, StatCard};
use crate::format::{
    formatear_diferencia_con_signo, formatear_dinero, formatear_periodo, formatear_porcentaje,
    periodo_actual,
};
use crate::store::{AppStore, AppStoreEvent};

const MAX_CATEGORIAS_DESTACADAS: usize = 4;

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

    fn render_seccion_presupuesto(&self, cx: &Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let periodo = periodo_actual();
        let periodo_txt = formatear_periodo(periodo);
        let formato = store.formato_numero();
        let monedas_pres = store.monedas_con_presupuesto(periodo);

        let resumenes: Vec<ResumenPresupuestoMensual> = monedas_pres
            .iter()
            .map(|moneda| store.resumen_presupuesto_mensual(periodo, moneda))
            .collect();

        let accion_ir = Button::new("resumen-ir-presupuesto")
            .outline()
            .small()
            .icon(IconName::ChartPie)
            .label(if resumenes.is_empty() {
                "Configurar presupuesto"
            } else {
                "Ver presupuesto"
            })
            .on_click(cx.listener(|_, _, _, cx| {
                cx.emit(ResumenEvent::IrAPresupuesto);
            }));

        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .child(format!("Presupuesto de {}", periodo_txt)),
                    )
                    .child(accion_ir),
            )
            .child(if resumenes.is_empty() {
                EmptyState::new(format!(
                    "No hay un presupuesto definido para {}. Usa «Configurar presupuesto» para comparar tus finanzas reales del mes.",
                    periodo_txt
                ))
                .into_any_element()
            } else {
                v_flex()
                    .gap_4()
                    .children(
                        resumenes
                            .iter()
                            .map(|resumen| render_tarjeta_presupuesto(resumen, formato, cx)),
                    )
                    .into_any_element()
            })
    }
}

fn prioridad_partida(partida: &EstadoPartidaPresupuesto) -> (u8, i64, String) {
    let nivel = match (partida.estado(), &partida.categoria.tipo) {
        (EstadoEjecucionPresupuesto::Excedido, _) => 0,
        (EstadoEjecucionPresupuesto::Atencion, DireccionFlujo::Salida) => 1,
        (EstadoEjecucionPresupuesto::SinPresupuesto, DireccionFlujo::Salida) => 2,
        (EstadoEjecucionPresupuesto::Atencion, DireccionFlujo::Entrada) => 3,
        (EstadoEjecucionPresupuesto::EnRango, _) => 4,
        (EstadoEjecucionPresupuesto::SinPresupuesto, DireccionFlujo::Entrada) => 5,
    };
    let peso_pct = partida
        .porcentaje_ejecucion()
        .map(|p| -((p * 100.0) as i64))
        .unwrap_or(-partida.real);
    (nivel, peso_pct, partida.categoria.nombre.to_lowercase())
}

fn seleccionar_categorias_destacadas(
    partidas: &[EstadoPartidaPresupuesto],
    limite: usize,
) -> Vec<&EstadoPartidaPresupuesto> {
    let mut ordenadas: Vec<&EstadoPartidaPresupuesto> = partidas.iter().collect();
    ordenadas.sort_by_key(|p| prioridad_partida(p));
    ordenadas.truncate(limite);
    ordenadas
}

fn render_bloque_flujo(
    titulo: &'static str,
    flujo: DireccionFlujo,
    totales: &TotalesFlujoPresupuesto,
    resumen: &ResumenPresupuestoMensual,
    formato: FormatoNumero,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let moneda = &resumen.moneda;
    let porcentaje = totales.porcentaje_ejecucion();
    let estado = totales.estado(&flujo);
    let diferencia = totales.diferencia(&flujo);

    let subtitulo = if totales.presupuestado > 0 {
        let dif_txt = match flujo {
            DireccionFlujo::Salida => {
                if diferencia >= 0 {
                    format!(
                        "Disponible: {}",
                        formatear_dinero(diferencia, moneda, formato)
                    )
                } else {
                    format!(
                        "Excedido: {}",
                        formatear_dinero(diferencia.saturating_abs(), moneda, formato)
                    )
                }
            }
            DireccionFlujo::Entrada => {
                if diferencia >= 0 {
                    format!(
                        "Sobre meta: {}",
                        formatear_dinero(diferencia, moneda, formato)
                    )
                } else {
                    format!(
                        "Faltante: {}",
                        formatear_dinero(diferencia.saturating_abs(), moneda, formato)
                    )
                }
            }
        };
        format!(
            "Meta: {} · {}",
            formatear_dinero(totales.presupuestado, moneda, formato),
            dif_txt
        )
    } else {
        "Sin meta asignada este mes".to_string()
    };

    v_flex()
        .flex_1()
        .min_w(rems(13.5))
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
                        .child(titulo),
                )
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
        .child(
            div()
                .text_base()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(formatear_dinero(totales.real, moneda, formato)),
        )
        .when(totales.presupuestado > 0, |col| {
            col.child(barra_progreso_presupuesto(porcentaje, estado, cx))
        })
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(subtitulo),
        )
        .into_any_element()
}

fn render_tarjeta_presupuesto(
    resumen: &ResumenPresupuestoMensual,
    formato: FormatoNumero,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let moneda = &resumen.moneda;
    let destacadas = seleccionar_categorias_destacadas(&resumen.partidas, MAX_CATEGORIAS_DESTACADAS);

    let balance_real = resumen.balance_real();
    let balance_pres = resumen.balance_presupuestado();
    let dif_balance = resumen.diferencia_balance();
    let color_dif_balance = if dif_balance < 0 {
        theme.danger
    } else if dif_balance > 0 {
        theme.success
    } else {
        theme.muted_foreground
    };

    let bloque_balance = v_flex()
        .flex_1()
        .min_w(rems(13.5))
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child("Balance neto real"),
        )
        .child(
            div()
                .text_base()
                .font_semibold()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(formatear_dinero(balance_real, moneda, formato)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_xs()
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "Proyectado: {}",
                            formatear_dinero(balance_pres, moneda, formato)
                        )),
                )
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .font_medium()
                        .text_color(color_dif_balance)
                        .child(format!(
                            "({})",
                            formatear_diferencia_con_signo(dif_balance, moneda, formato)
                        )),
                ),
        );

    let aviso_pendientes = (resumen.movimientos_pendientes_excluidos > 0).then(|| {
        let n = resumen.movimientos_pendientes_excluidos;
        if n == 1 {
            "Solo movimientos completados · 1 pendiente excluido".to_string()
        } else {
            format!("Solo movimientos completados · {n} pendientes excluidos")
        }
    });

    v_flex()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .p_4()
        .gap_4()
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
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(theme.foreground)
                                .child(format!("Real vs Presupuesto ({})", moneda.codigo)),
                        )
                        .when(resumen.gastos.presupuestado > 0, |row| {
                            row.child(tag_estado_presupuesto(
                                resumen.gastos.estado(&DireccionFlujo::Salida),
                                &DireccionFlujo::Salida,
                            ))
                        }),
                )
                .when_some(aviso_pendientes, |row, aviso| {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(aviso),
                    )
                }),
        )
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_start()
                .gap_6()
                .child(render_bloque_flujo(
                    "Gastos",
                    DireccionFlujo::Salida,
                    &resumen.gastos,
                    resumen,
                    formato,
                    cx,
                ))
                .child(render_bloque_flujo(
                    "Ingresos",
                    DireccionFlujo::Entrada,
                    &resumen.ingresos,
                    resumen,
                    formato,
                    cx,
                ))
                .child(bloque_balance),
        )
        .when(!destacadas.is_empty(), |card| {
            card.child(
                v_flex()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.muted_foreground)
                            .child("Seguimiento por categoría"),
                    )
                    .children(destacadas.into_iter().map(|partida| {
                        let estado = partida.estado();
                        let pct = partida.porcentaje_ejecucion();
                        let comparativa = if partida.tiene_presupuesto() {
                            format!(
                                "{} / {}",
                                formatear_dinero(partida.real, moneda, formato),
                                formatear_dinero(partida.presupuestado, moneda, formato)
                            )
                        } else {
                            formatear_dinero(partida.real, moneda, formato)
                        };

                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .py_1()
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_sm()
                                            .text_color(theme.foreground)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(partida.categoria.nombre.clone()),
                                    )
                                    .child(tag_estado_presupuesto(
                                        estado,
                                        &partida.categoria.tipo,
                                    )),
                            )
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(theme.mono_font_family.clone())
                                            .text_color(theme.foreground)
                                            .child(comparativa),
                                    )
                                    .when_some(pct, |row, p| {
                                        row.child(
                                            div()
                                                .min_w(rems(3.5))
                                                .text_right()
                                                .text_xs()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.muted_foreground)
                                                .child(formatear_porcentaje(p)),
                                        )
                                    }),
                            )
                    })),
            )
        })
        .into_any_element()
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
            .child(self.render_seccion_presupuesto(cx))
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

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{
        Categoria, CategoriaId, DireccionFlujo, EstadoPartidaPresupuesto, PresupuestoId,
    };

    use super::seleccionar_categorias_destacadas;

    fn partida(
        id: i64,
        nombre: &str,
        tipo: DireccionFlujo,
        presupuestado: i64,
        real: i64,
    ) -> EstadoPartidaPresupuesto {
        EstadoPartidaPresupuesto {
            presupuesto_id: (presupuestado > 0).then_some(PresupuestoId(id)),
            categoria: Categoria {
                id: CategoriaId(id),
                nombre: nombre.to_string(),
                tipo,
            },
            presupuestado,
            real,
        }
    }

    #[test]
    fn destacadas_priorizan_excedidas_y_cercanas_al_limite() {
        let partidas = vec![
            partida(1, "Salario", DireccionFlujo::Entrada, 300_000, 300_000),
            partida(2, "Transporte", DireccionFlujo::Salida, 20_000, 10_000),
            partida(3, "Servicios", DireccionFlujo::Salida, 30_000, 27_000),
            partida(4, "Alimentación", DireccionFlujo::Salida, 50_000, 62_000),
            partida(5, "Ocio", DireccionFlujo::Salida, 0, 8_000),
        ];

        let top = seleccionar_categorias_destacadas(&partidas, 4);
        let nombres: Vec<&str> = top.iter().map(|p| p.categoria.nombre.as_str()).collect();
        assert_eq!(
            nombres,
            vec!["Alimentación", "Servicios", "Ocio", "Salario"]
        );
    }
}
