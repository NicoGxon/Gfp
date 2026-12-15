use gfp_dominio::entidades::{
    Categoria, CategoriaId, DireccionFlujo, Moneda, PeriodoMensual, Presupuesto, PresupuestoId,
};
use gfp_dominio::servicios::presupuesto_servicio::SolicitudPresupuesto;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    ANCHO_COMPACTO, FormularioDialog, abrir_dialog_confirmar, abrir_dialog_formulario,
};
use crate::components::escala::rem_seguro;
use crate::components::form::{desplegable, error_banner, form_field};
use crate::components::money_input::campo_monto;
use crate::format::{
    formatear_dinero, formatear_monto_editable, formatear_periodo, parsear_monto,
};
use crate::store::AppStore;

pub struct PresupuestoForm {
    store: Entity<AppStore>,
    periodo: PeriodoMensual,
    moneda: Moneda,
    editar_id: Option<PresupuestoId>,
    categorias: Vec<Categoria>,
    categoria_id: Option<CategoriaId>,
    monto_input: Entity<InputState>,
    error: Option<String>,
}

impl PresupuestoForm {
    pub fn new(
        store: Entity<AppStore>,
        periodo: PeriodoMensual,
        moneda: Moneda,
        editar: Option<&Presupuesto>,
        categoria_preseleccionada: Option<CategoriaId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut categorias = store.read(cx).categorias().to_vec();
        categorias.sort_by(|a, b| {
            let orden_flujo = |t: &DireccionFlujo| match t {
                DireccionFlujo::Salida => 0u8,
                DireccionFlujo::Entrada => 1u8,
            };
            (orden_flujo(&a.tipo), a.nombre.to_lowercase(), a.id).cmp(&(
                orden_flujo(&b.tipo),
                b.nombre.to_lowercase(),
                b.id,
            ))
        });

        let editar_id = editar.map(|p| p.id);
        let categoria_id = editar
            .map(|p| p.categoria_id)
            .or_else(|| {
                categoria_preseleccionada.filter(|id| categorias.iter().any(|c| c.id == *id))
            })
            .or_else(|| {
                // Priorizar la primera categoría sin presupuesto en este período/moneda
                let existentes: Vec<CategoriaId> = store
                    .read(cx)
                    .presupuestos()
                    .iter()
                    .filter(|p| p.periodo == periodo && p.monto.moneda.codigo == moneda.codigo)
                    .map(|p| p.categoria_id)
                    .collect();
                categorias
                    .iter()
                    .find(|c| !existentes.contains(&c.id))
                    .or_else(|| categorias.first())
                    .map(|c| c.id)
            });

        let formato = store.read(cx).formato_numero();
        let monto_inicial = editar
            .map(|p| formatear_monto_editable(p.monto.monto, moneda.decimales, formato))
            .unwrap_or_default();

        let monto_input = campo_monto(monto_inicial, formato, window, cx);

        Self {
            store,
            periodo,
            moneda,
            editar_id,
            categorias,
            categoria_id,
            monto_input,
            error: None,
        }
    }

    fn presupuesto_existente_para_seleccion(&self, cx: &App) -> Option<Presupuesto> {
        let cat_id = self.categoria_id?;
        self.store
            .read(cx)
            .presupuestos()
            .iter()
            .find(|p| {
                p.periodo == self.periodo
                    && p.categoria_id == cat_id
                    && p.monto.moneda.codigo == self.moneda.codigo
            })
            .cloned()
    }
}

impl FormularioDialog for PresupuestoForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let formato = self.store.read(cx).formato_numero();
        let texto_monto = self.monto_input.read(cx).value();
        let monto = parsear_monto(&texto_monto, self.moneda.decimales, false, formato)
            .map_err(|msg| format!("Monto inválido: {}", msg))?;
        if monto <= 0 {
            return Err("El monto presupuestado debe ser mayor que cero.".to_string());
        }

        if let Some(id) = self.editar_id {
            let nombre_cat = self
                .categoria_id
                .and_then(|cid| self.categorias.iter().find(|c| c.id == cid))
                .map(|c| c.nombre.clone())
                .unwrap_or_else(|| "la categoría".to_string());
            return self
                .store
                .update(cx, |s, cx| s.actualizar_presupuesto(id, monto, cx))
                .map(|p| {
                    format!(
                        "Presupuesto de '{}' actualizado a {}.",
                        nombre_cat,
                        formatear_dinero(p.monto.monto, &p.monto.moneda, formato)
                    )
                })
                .map_err(|err| err.to_string());
        }

        let Some(categoria_id) = self.categoria_id else {
            return Err("Primero debes crear al menos una categoría en Catálogos.".to_string());
        };
        let nombre_cat = self
            .categorias
            .iter()
            .find(|c| c.id == categoria_id)
            .map(|c| c.nombre.clone())
            .unwrap_or_else(|| format!("Categoría #{}", categoria_id));
        let ya_existia = self.presupuesto_existente_para_seleccion(cx).is_some();

        let periodo = self.periodo;
        let codigo_moneda = self.moneda.codigo.clone();

        self.store
            .update(cx, |s, cx| {
                s.definir_presupuesto(
                    SolicitudPresupuesto {
                        periodo,
                        categoria_id,
                        codigo_moneda,
                        monto,
                    },
                    cx,
                )
            })
            .map(|p| {
                let importe = formatear_dinero(p.monto.monto, &p.monto.moneda, formato);
                if ya_existia {
                    format!(
                        "Presupuesto de '{}' actualizado a {} para {}.",
                        nombre_cat,
                        importe,
                        formatear_periodo(periodo)
                    )
                } else {
                    format!(
                        "Presupuesto de '{}' asignado en {} para {}.",
                        nombre_cat,
                        importe,
                        formatear_periodo(periodo)
                    )
                }
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for PresupuestoForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let formato = self.store.read(cx).formato_numero();
        let periodo_txt = formatear_periodo(self.periodo);

        let nota_contexto = if let Some(cat) = self
            .editar_id
            .and_then(|_| self.categoria_id)
            .and_then(|cid| self.categorias.iter().find(|c| c.id == cid))
        {
            let flujo = match cat.tipo {
                DireccionFlujo::Entrada => "Ingreso",
                DireccionFlujo::Salida => "Gasto",
            };
            format!(
                "{} ({}) · {} · {}",
                cat.nombre, flujo, periodo_txt, self.moneda.codigo
            )
        } else {
            format!("Período: {} · Moneda: {}", periodo_txt, self.moneda.codigo)
        };

        let aviso_existente = if self.editar_id.is_none() {
            self.presupuesto_existente_para_seleccion(cx).map(|p| {
                format!(
                    "Esta categoría ya tiene {} presupuestados este mes; al guardar se actualizará su monto.",
                    formatear_dinero(p.monto.monto, &p.monto.moneda, formato)
                )
            })
        } else {
            None
        };

        let selector_categoria = if self.editar_id.is_none() {
            if self.categorias.is_empty() {
                Some(
                    error_banner(
                        "No hay categorías registradas. Crea una primero en Catálogos.",
                        cx,
                    )
                    .into_any_element(),
                )
            } else if let Some(sel) = self.categoria_id {
                let opciones = self
                    .categorias
                    .iter()
                    .map(|c| {
                        let sufijo = match c.tipo {
                            DireccionFlujo::Entrada => "Ingreso",
                            DireccionFlujo::Salida => "Gasto",
                        };
                        (c.id, format!("{} ({})", c.nombre, sufijo))
                    })
                    .collect();
                Some(
                    form_field(
                        "Categoría",
                        desplegable(
                            "pres-categoria",
                            opciones,
                            sel,
                            |this, id| this.categoria_id = Some(id),
                            cx,
                        ),
                        cx,
                    )
                    .into_any_element(),
                )
            } else {
                None
            }
        } else {
            None
        };

        v_flex()
            .gap_3()
            .child(
                div()
                    .p_3()
                    .rounded(theme.radius)
                    .bg(theme.secondary)
                    .border_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(nota_contexto),
            )
            .when_some(selector_categoria, |el, sel| el.child(sel))
            .child(form_field(
                format!("Monto presupuestado ({})", self.moneda.codigo),
                Input::new(&self.monto_input).text_right(),
                cx,
            ))
            .when_some(aviso_existente, |el, aviso| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(aviso),
                )
            })
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

pub fn abrir_dialog_presupuesto(
    store: Entity<AppStore>,
    periodo: PeriodoMensual,
    moneda: Moneda,
    editar: Option<Presupuesto>,
    categoria_preseleccionada: Option<CategoriaId>,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = if editar.is_some() {
        "Editar presupuesto"
    } else {
        "Asignar presupuesto"
    };
    let accion = if editar.is_some() {
        "Guardar cambios"
    } else {
        "Guardar presupuesto"
    };
    let form = cx.new(|cx| {
        PresupuestoForm::new(
            store,
            periodo,
            moneda,
            editar.as_ref(),
            categoria_preseleccionada,
            window,
            cx,
        )
    });
    abrir_dialog_formulario(titulo, ANCHO_COMPACTO, accion, form, window, cx);
}

pub fn abrir_dialog_eliminar_presupuesto(
    store: Entity<AppStore>,
    id: PresupuestoId,
    nombre_categoria: String,
    periodo: PeriodoMensual,
    window: &mut Window,
    cx: &mut App,
) {
    let periodo_txt = formatear_periodo(periodo);
    let mensaje = format!(
        "¿Seguro que deseas quitar el presupuesto de '{}' para {}? Los movimientos registrados no se modificarán.",
        nombre_categoria, periodo_txt
    );

    abrir_dialog_confirmar(
        "Quitar presupuesto",
        mensaje,
        "Quitar",
        move |_window, cx| {
            store
                .update(cx, |s, cx| s.eliminar_presupuesto(id, cx))
                .map(|_| {
                    format!(
                        "Presupuesto de '{}' eliminado de {}.",
                        nombre_categoria, periodo_txt
                    )
                })
                .map_err(|err| err.to_string())
        },
        window,
        cx,
    );
}

pub fn abrir_dialog_copiar_mes(
    store: Entity<AppStore>,
    origen: PeriodoMensual,
    destino: PeriodoMensual,
    codigo_moneda: String,
    window: &mut Window,
    cx: &mut App,
) {
    let origen_txt = formatear_periodo(origen);
    let destino_txt = formatear_periodo(destino);
    let mensaje = format!(
        "Se copiarán las partidas en {} de {} hacia {}. Las categorías que ya tengan monto en {} conservarán su ajuste actual.",
        codigo_moneda, origen_txt, destino_txt, destino_txt
    );

    window.open_dialog(cx, move |dialog, window, _cx| {
        let store = store.clone();
        let codigo_moneda = codigo_moneda.clone();
        let origen_txt = origen_txt.clone();
        let destino_txt = destino_txt.clone();

        dialog
            .title("Copiar mes anterior")
            .centered()
            .w(ANCHO_COMPACTO.to_pixels(rem_seguro(window.rem_size())))
            .child(div().py_2().text_sm().child(mensaje.clone()))
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dialog-copiar-cancelar")
                            .outline()
                            .label("Cancelar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("dialog-copiar-ok")
                            .primary()
                            .label("Copiar presupuesto")
                            .on_click(move |_, window, cx| {
                                let res = store.update(cx, |s, cx| {
                                    s.copiar_presupuesto_mes(origen, destino, &codigo_moneda, cx)
                                });
                                window.close_dialog(cx);
                                match res {
                                    Ok(r) if r.copiados == 0 && r.omitidos == 0 => {
                                        window.push_notification(
                                            Notification::info(format!(
                                                "No había partidas en {} durante {} para copiar.",
                                                codigo_moneda, origen_txt
                                            )),
                                            cx,
                                        );
                                    }
                                    Ok(r) if r.copiados == 0 => {
                                        window.push_notification(
                                            Notification::info(format!(
                                                "Todas las categorías de {} ({}) ya estaban definidas en {}.",
                                                origen_txt, r.omitidos, destino_txt
                                            )),
                                            cx,
                                        );
                                    }
                                    Ok(r) if r.omitidos == 0 => {
                                        window.push_notification(
                                            Notification::success(format!(
                                                "Se copiaron {} partida(s) de {} a {}.",
                                                r.copiados, origen_txt, destino_txt
                                            )),
                                            cx,
                                        );
                                    }
                                    Ok(r) => {
                                        window.push_notification(
                                            Notification::success(format!(
                                                "Se copiaron {} partida(s) de {} a {} ({} ya existente(s) se mantuvieron).",
                                                r.copiados, origen_txt, destino_txt, r.omitidos
                                            )),
                                            cx,
                                        );
                                    }
                                    Err(err) => {
                                        window.push_notification(
                                            Notification::error(err.to_string()),
                                            cx,
                                        );
                                    }
                                }
                            }),
                    ),
            )
    });
}
