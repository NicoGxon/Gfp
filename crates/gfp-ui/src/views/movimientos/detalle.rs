use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    ClasificacionTransaccion, EstadoTransaccion, Moneda, Movimiento, ProgresoDeuda,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
use crate::components::badges::barra_progreso;
use crate::components::dialogs::{
    ALTO_DETALLE, ALTO_DETALLE_DEUDA, ANCHO_DETALLE, ConfigVentanaModal, OpcionesVentanaModal,
    abrir_ventana_modal,
};
use crate::components::escala::rem_seguro;
use crate::format::{
    etiqueta_clasificacion, etiqueta_conteo_pagos, etiqueta_deuda_vinculada, etiqueta_estado,
    etiqueta_flujo, formatear_dinero, formatear_plazo_cuotas, formatear_porcentaje,
};
use crate::store::AppStore;

use super::tabla::FilaMovimiento;
use super::transferencia::abrir_dialog_pago_deuda;

struct PagoDetalle {
    fecha: String,
    origen: String,
    monto: String,
}

struct DetalleDeuda {
    progreso: ProgresoDeuda,
    pagos: Vec<PagoDetalle>,
    plazo: Option<String>,
    puede_pagar: bool,
}

struct ContextoDetalle {
    formato_num: FormatoNumero,
    deuda_vinculada: Option<String>,
    detalle_deuda: Option<DetalleDeuda>,
}

fn preparar_contexto_detalle(store: &AppStore, mov: &Movimiento) -> ContextoDetalle {
    let formato_num = store.formato_numero();
    let formato_fecha = store.formato_fecha();

    let detalle_deuda = store.progreso_deuda(mov).map(|progreso| {
        let pagos = store
            .pagos_de_deuda(mov.id)
            .into_iter()
            .map(|pago| {
                let fecha = pago.fecha.format(formato_fecha.patron()).to_string();
                let monto = formatear_dinero(pago.monto.monto, &pago.monto.moneda, formato_num);
                let origen = pago
                    .movimiento_asociado_id
                    .and_then(|asoc_id| store.movimiento(asoc_id))
                    .map(|salida| store.nombre_cuenta(salida.cuenta_id))
                    .unwrap_or_else(|| store.nombre_cuenta(pago.cuenta_id));
                PagoDetalle {
                    fecha,
                    origen,
                    monto,
                }
            })
            .collect();
        let puede_pagar = mov.estado == EstadoTransaccion::Pendiente
            && store.tiene_cuenta_operativa_para_pago(mov.cuenta_id, &mov.monto.moneda);
        DetalleDeuda {
            progreso,
            pagos,
            plazo: formatear_plazo_cuotas(mov),
            puede_pagar,
        }
    });

    ContextoDetalle {
        formato_num,
        deuda_vinculada: store.deuda_vinculada_de(mov).map(etiqueta_deuda_vinculada),
        detalle_deuda,
    }
}

fn render_linea_detalle(etiqueta: &'static str, valor: String, cx: &App) -> Div {
    let theme = cx.theme();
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
}

fn render_pagos_vinculados(pagos: &[PagoDetalle], cx: &App) -> Div {
    let theme = cx.theme();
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
        .children(pagos.iter().map(|pago| {
            h_flex()
                .w_full()
                .justify_between()
                .gap_2()
                .text_xs()
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(format!("{} · {}", pago.fecha, pago.origen)),
                )
                .child(
                    div()
                        .font_medium()
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.foreground)
                        .child(pago.monto.clone()),
                )
        }))
}

fn render_seccion_deuda(
    detalle: &DetalleDeuda,
    moneda: &Moneda,
    formato_num: FormatoNumero,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let prog = detalle.progreso;
    let pct = prog.porcentaje_pagado();
    let color_barra = if prog.saldada() {
        theme.success
    } else {
        theme.warning
    };
    let cuotas_texto = match prog.cuotas_totales {
        Some(total) => format!("{} / {}", prog.cuotas_pagadas, total),
        None => etiqueta_conteo_pagos(prog.cuotas_pagadas),
    };
    let fila_saldo = if prog.excedente > 0 {
        render_linea_detalle(
            "Saldo adelantado",
            formatear_dinero(prog.excedente, moneda, formato_num),
            cx,
        )
    } else {
        render_linea_detalle(
            "Restante",
            formatear_dinero(prog.saldo_pendiente, moneda, formato_num),
            cx,
        )
    };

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
        .child(barra_progreso(pct, color_barra, cx))
        .child(render_linea_detalle(
            "Pagado",
            formatear_dinero(prog.monto_pagado, moneda, formato_num),
            cx,
        ))
        .child(fila_saldo)
        .child(render_linea_detalle("Cuotas", cuotas_texto, cx))
        .when_some(detalle.plazo.clone(), |el, plazo| {
            el.child(render_linea_detalle("Plazo estipulado", plazo, cx))
        })
        .when(!detalle.pagos.is_empty(), |el| {
            el.child(render_pagos_vinculados(&detalle.pagos, cx))
        })
}

fn render_footer_detalle(
    puede_pagar: bool,
    store: Entity<AppStore>,
    mov: Movimiento,
    ventana_padre: AnyWindowHandle,
) -> Div {
    if puede_pagar {
        h_flex()
            .w_full()
            .justify_end()
            .gap_2()
            .child(
                Button::new("mov-detalle-cerrar")
                    .outline()
                    .etiqueta("Cerrar")
                    .on_click(|_, window, _| {
                        window.remove_window();
                    }),
            )
            .child(
                Button::new("mov-detalle-pagar")
                    .primary()
                    .icon(IconName::ArrowLeftRight)
                    .etiqueta("Registrar pago")
                    .on_click(move |_, window, cx| {
                        window.remove_window();
                        let store = store.clone();
                        let mov = mov.clone();
                        let _ = ventana_padre.update(cx, |_, parent_window, cx| {
                            abrir_dialog_pago_deuda(store, mov, parent_window, cx);
                        });
                    }),
            )
    } else {
        h_flex().w_full().justify_end().child(
            Button::new("mov-detalle-cerrar")
                .primary()
                .etiqueta("Cerrar")
                .on_click(|_, window, _| {
                    window.remove_window();
                }),
        )
    }
}

pub(super) fn abrir_dialog_detalle(
    store: Entity<AppStore>,
    fila: FilaMovimiento,
    window: &mut Window,
    cx: &mut App,
) {
    let contexto = preparar_contexto_detalle(store.read(cx), &fila.movimiento);
    let tiene_deuda = contexto.detalle_deuda.is_some();
    let puede_pagar = contexto
        .detalle_deuda
        .as_ref()
        .is_some_and(|d| d.puede_pagar);
    let mov_para_pago = fila.movimiento.clone();
    let store_para_pago = store.clone();
    let titulo: SharedString = format!("Movimiento #{}", fila.movimiento.id).into();
    let titulo_ventana = titulo.clone();
    let rem = rem_seguro(window.rem_size());
    let ancho = ANCHO_DETALLE.to_pixels(rem);
    let alto = if tiene_deuda {
        ALTO_DETALLE_DEUDA
    } else {
        ALTO_DETALLE
    }
    .to_pixels(rem);
    let ventana_padre = window.window_handle();

    abrir_ventana_modal(
        window,
        ConfigVentanaModal {
            titulo: titulo_ventana,
            tamano: size(ancho, alto),
            tamano_min: size(px(340.), px(260.)),
            al_abrir: None,
        },
        move |_, _| {
            let opciones = OpcionesVentanaModal {
                titulo: titulo.clone(),
                cuerpo_sin_relleno: false,
                on_ok: None,
                on_close: None,
            };

            let cuerpo = Box::new(move |_: &mut Window, cx: &mut App| {
                let theme = cx.theme();
                let seccion_deuda = contexto.detalle_deuda.as_ref().map(|detalle| {
                    render_seccion_deuda(
                        detalle,
                        &fila.movimiento.monto.moneda,
                        contexto.formato_num,
                        cx,
                    )
                });
                let categoria = if matches!(
                    fila.movimiento.transaccion,
                    ClasificacionTransaccion::Transferencia
                ) {
                    "Movimiento entre cuentas".into()
                } else {
                    fila.categoria.clone()
                };

                v_flex()
                    .gap_2()
                    .py_1()
                    .child(render_linea_detalle("Fecha", fila.fecha.clone(), cx))
                    .child(render_linea_detalle("Cuenta", fila.cuenta.clone(), cx))
                    .child(render_linea_detalle("Categoría", categoria, cx))
                    .child(render_linea_detalle(
                        "Tipo",
                        etiqueta_clasificacion(&fila.movimiento.transaccion).to_string(),
                        cx,
                    ))
                    .child(render_linea_detalle(
                        "Estado",
                        etiqueta_estado(&fila.movimiento.estado).to_string(),
                        cx,
                    ))
                    .child(render_linea_detalle(
                        "Flujo",
                        etiqueta_flujo(&fila.movimiento.tipo).into(),
                        cx,
                    ))
                    .child(render_linea_detalle("Monto", fila.monto.clone(), cx))
                    .when_some(contexto.deuda_vinculada.clone(), |el, texto| {
                        el.child(render_linea_detalle("Deuda vinculada", texto, cx))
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
                    )
                    .into_any_element()
            });

            let pie = Box::new(move |_: &mut Window, _: &mut App| {
                render_footer_detalle(
                    puede_pagar,
                    store_para_pago.clone(),
                    mov_para_pago.clone(),
                    ventana_padre,
                )
                .into_any_element()
            });

            (opciones, cuerpo, Some(pie))
        },
        cx,
    );
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gfp_dominio::entidades::{
        ClasificacionTransaccion, Dinero, DireccionFlujo, EstadoTransaccion, NaiveDate,
        NuevaCuenta, TipoCuenta,
    };
    use gfp_dominio::servicios::movimiento_servicio::SolicitudMovimiento;
    use gpui_kit::TestAppContext;

    use super::preparar_contexto_detalle;
    use crate::test_support::abrir_store_en_memoria;

    #[gpui_kit::test]
    fn preparar_contexto_detalle_excluye_cuentas_inversion_como_origen_de_pago(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        let (cop, deuda) = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let visa = s
                .crear_cuenta(
                    NuevaCuenta {
                        nombre: "Visa".into(),
                        tipo: TipoCuenta::TarjetaCredito,
                        moneda: cop.clone(),
                        saldo: 0,
                    },
                    cx,
                )
                .unwrap();
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "CDT".into(),
                    tipo: TipoCuenta::Inversion,
                    moneda: cop.clone(),
                    saldo: 1_000_000,
                },
                cx,
            )
            .unwrap();
            let deuda = s
                .registrar_movimiento(
                    SolicitudMovimiento {
                        cuenta_id: visa.id,
                        categoria_id: None,
                        fecha: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
                        monto: Dinero {
                            monto: 200_000,
                            moneda: cop.clone(),
                        },
                        transaccion: ClasificacionTransaccion::Gasto,
                        tipo: DireccionFlujo::Salida,
                        descripcion: "Compra".into(),
                        estado: EstadoTransaccion::Pendiente,
                        cuotas_totales: Some(2),
                    },
                    cx,
                )
                .unwrap();
            (cop, deuda)
        });

        // Solo con tarjeta e inversión en la misma moneda no se habilita el pago.
        store.read_with(cx, |s, _| {
            let ctx = preparar_contexto_detalle(s, &deuda);
            assert!(!ctx.detalle_deuda.unwrap().puede_pagar);
        });

        // Al registrar una cuenta operativa en COP ya se puede pagar la deuda.
        store.update(cx, |s, cx| {
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop,
                    saldo: 500_000,
                },
                cx,
            )
            .unwrap();
        });
        store.read_with(cx, |s, _| {
            let ctx = preparar_contexto_detalle(s, &deuda);
            assert!(ctx.detalle_deuda.unwrap().puede_pagar);
        });
    }
}
