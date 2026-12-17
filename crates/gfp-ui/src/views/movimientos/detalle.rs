use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, StyledExt, WindowExt, h_flex, v_flex};
use gpui_kit::*;

use crate::components::dialogs::ANCHO_DETALLE;
use crate::components::escala::rem_seguro;
use crate::format::{etiqueta_clasificacion, etiqueta_estado, etiqueta_flujo};

use super::tabla::FilaMovimiento;

pub(super) fn abrir_dialog_detalle(fila: FilaMovimiento, window: &mut Window, cx: &mut App) {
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
                            gfp_dominio::entidades::ClasificacionTransaccion::Transferencia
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
            .footer(
                h_flex().w_full().justify_end().child(
                    Button::new("mov-detalle-cerrar")
                        .primary()
                        .label("Cerrar")
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ),
            )
    });
}
