use gfp_dominio::entidades::{ClasificacionTransaccion, EstadoTransaccion};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, StyledExt, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::ANCHO_DETALLE;
use crate::components::escala::rem_seguro;
use crate::format::{
    etiqueta_clasificacion, etiqueta_estado, etiqueta_flujo, formatear_dinero, formatear_periodo,
    formatear_porcentaje,
};
use crate::store::AppStore;

use super::tabla::FilaMovimiento;
use super::transferencia::abrir_dialog_pago_deuda;

pub(super) fn abrir_dialog_detalle(
    store: Entity<AppStore>,
    fila: FilaMovimiento,
    window: &mut Window,
    cx: &mut App,
) {
    let (progreso, pagos_detalle, deuda_vinculada_texto, puede_pagar) = {
        let s = store.read(cx);
        let formato_num = s.formato_numero();
        let formato_fecha = s.formato_fecha();
        let mov = &fila.movimiento;

        let progreso = s.progreso_deuda(mov);
        let pagos_detalle: Vec<(String, String, String)> = if progreso.is_some() {
            s.pagos_de_deuda(mov.id)
                .into_iter()
                .map(|pago| {
                    let fecha = pago.fecha.format(formato_fecha.patron()).to_string();
                    let monto = formatear_dinero(pago.monto.monto, &pago.monto.moneda, formato_num);
                    let origen = pago
                        .movimiento_asociado_id
                        .and_then(|asoc_id| s.movimiento(asoc_id))
                        .map(|salida| s.nombre_cuenta(salida.cuenta_id))
                        .unwrap_or_else(|| s.nombre_cuenta(pago.cuenta_id));
                    (fecha, origen, monto)
                })
                .collect()
        } else {
            Vec::new()
        };

        let deuda_vinculada_texto = s.deuda_vinculada_de(mov).map(|deuda| {
            if deuda.descripcion.is_empty() {
                format!("Deuda #{}", deuda.id)
            } else {
                format!("#{} · {}", deuda.id, deuda.descripcion)
            }
        });

        let puede_pagar = progreso.is_some()
            && mov.estado == EstadoTransaccion::Pendiente
            && s.cuentas()
                .iter()
                .any(|c| c.id != mov.cuenta_id && c.moneda == mov.monto.moneda);

        (progreso, pagos_detalle, deuda_vinculada_texto, puede_pagar)
    };

    let formato_num = store.read(cx).formato_numero();
    let mov_para_pago = fila.movimiento.clone();
    let store_para_pago = store.clone();

    window.open_dialog(cx, move |dialog, window, cx| {
        let theme = cx.theme();
        let linea = |etiqueta: &'static str, valor: String| {
            h_flex()
                .w_full()
                .justify_between()
                .gap_4()
                .py_1()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(etiqueta),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_right()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .child(valor),
                )
        };

        let seccion_deuda = progreso.map(|prog| {
            let moneda = &fila.movimiento.monto.moneda;
            let pct = prog.porcentaje_pagado();
            let fraccion = (pct / 100.0).clamp(0.0, 1.0) as f32;
            let color_barra = if prog.saldada() {
                theme.success
            } else {
                theme.warning
            };
            let cuotas_texto = match prog.cuotas_totales {
                Some(total) => format!("{} / {}", prog.cuotas_pagadas, total),
                None => format!(
                    "{} {}",
                    prog.cuotas_pagadas,
                    if prog.cuotas_pagadas == 1 {
                        "pago"
                    } else {
                        "pagos"
                    }
                ),
            };
            let plazo_texto = fila.movimiento.periodo_inicio_cuotas().map(|inicio| {
                let fin = fila.movimiento.periodo_fin_estipulado();
                if inicio == fin {
                    formatear_periodo(inicio)
                } else {
                    format!("{} – {}", formatear_periodo(inicio), formatear_periodo(fin))
                }
            });

            v_flex()
                .gap_2()
                .pt_2()
                .border_t_1()
                .border_color(theme.border)
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.muted_foreground)
                                .child("Seguimiento de deuda"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(color_barra)
                                .child(formatear_porcentaje(pct)),
                        ),
                )
                .child(
                    div()
                        .h(rems(0.375))
                        .w_full()
                        .rounded(theme.radius)
                        .bg(theme.secondary)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(fraccion))
                                .rounded(theme.radius)
                                .bg(color_barra),
                        ),
                )
                .child(linea(
                    "Pagado",
                    formatear_dinero(prog.monto_pagado, moneda, formato_num),
                ))
                .child(if prog.excedente > 0 {
                    linea(
                        "Saldo adelantado",
                        formatear_dinero(prog.excedente, moneda, formato_num),
                    )
                } else {
                    linea(
                        "Restante",
                        formatear_dinero(prog.saldo_pendiente, moneda, formato_num),
                    )
                })
                .child(linea("Cuotas", cuotas_texto))
                .when_some(plazo_texto, |el, plazo| {
                    el.child(linea("Plazo estipulado", plazo))
                })
                .when(!pagos_detalle.is_empty(), |el| {
                    el.child(
                        v_flex()
                            .gap_1()
                            .pt_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(theme.muted_foreground)
                                    .child("Pagos vinculados"),
                            )
                            .children(pagos_detalle.iter().map(|(fecha, origen, monto)| {
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .gap_2()
                                    .text_xs()
                                    .child(
                                        div()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("{fecha} · {origen}")),
                                    )
                                    .child(
                                        div()
                                            .font_medium()
                                            .font_family(theme.mono_font_family.clone())
                                            .text_color(theme.foreground)
                                            .child(monto.clone()),
                                    )
                            })),
                    )
                })
        });

        let mov_pago = mov_para_pago.clone();
        let store_pago = store_para_pago.clone();

        dialog
            .centered()
            .title(format!("Movimiento #{}", fila.movimiento.id))
            .w(ANCHO_DETALLE.to_pixels(rem_seguro(window.rem_size())))
            .child(
                v_flex()
                    .gap_2()
                    .py_2()
                    .child(linea("Fecha", fila.fecha.clone()))
                    .child(linea("Cuenta", fila.cuenta.clone()))
                    .child(linea(
                        "Categoría",
                        if matches!(
                            fila.movimiento.transaccion,
                            ClasificacionTransaccion::Transferencia
                        ) {
                            "Movimiento entre cuentas".into()
                        } else {
                            fila.categoria.clone()
                        },
                    ))
                    .child(linea(
                        "Tipo",
                        etiqueta_clasificacion(&fila.movimiento.transaccion).to_string(),
                    ))
                    .child(linea(
                        "Estado",
                        etiqueta_estado(&fila.movimiento.estado).to_string(),
                    ))
                    .child(linea(
                        "Flujo",
                        etiqueta_flujo(&fila.movimiento.tipo).into(),
                    ))
                    .child(linea("Monto", fila.monto.clone()))
                    .when_some(deuda_vinculada_texto.clone(), |el, texto| {
                        el.child(linea("Deuda vinculada", texto))
                    })
                    .when_some(seccion_deuda, |el, seccion| el.child(seccion))
                    .child(
                        v_flex()
                            .gap_1()
                            .pt_2()
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(theme.muted_foreground)
                                    .child("Descripción"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.foreground)
                                    .child(fila.descripcion.clone()),
                            ),
                    ),
            )
            .footer(if puede_pagar {
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("mov-detalle-cerrar")
                            .outline()
                            .label("Cerrar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("mov-detalle-pagar")
                            .primary()
                            .icon(IconName::ArrowLeftRight)
                            .label("Registrar pago")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                abrir_dialog_pago_deuda(
                                    store_pago.clone(),
                                    mov_pago.clone(),
                                    window,
                                    cx,
                                );
                            }),
                    )
            } else {
                h_flex().w_full().justify_end().child(
                    Button::new("mov-detalle-cerrar")
                        .primary()
                        .label("Cerrar")
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                )
            })
    });
}
