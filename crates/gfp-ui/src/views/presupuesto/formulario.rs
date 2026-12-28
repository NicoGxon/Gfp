use gfp_dominio::entidades::{
    Categoria, CategoriaId, DireccionFlujo, Moneda, PeriodoMensual, Presupuesto, PresupuestoId,
};
use gfp_dominio::servicios::presupuesto_servicio::{
    ResultadoCopiaPresupuesto, SolicitudPresupuesto,
};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::tag_flujo;
use crate::components::dialogs::{
    ALTO_COMPACTO, ANCHO_COMPACTO, AvisoConfirmacion, EstiloConfirmacion, FormularioDialog,
    abrir_dialog_confirmar, abrir_dialog_confirmar_accion, abrir_dialog_formulario,
};
use crate::components::form::{desplegable_opcional, error_banner, form_field};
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

    fn categoria_actual(&self) -> Option<&Categoria> {
        let cid = self.categoria_id?;
        self.categorias.iter().find(|c| c.id == cid)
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
        enum OperacionPresupuesto {
            Editar { id: PresupuestoId, nombre_cat: String },
            Crear(Categoria),
        }

        let operacion = match self.editar_id {
            Some(id) => OperacionPresupuesto::Editar {
                id,
                nombre_cat: self
                    .categoria_actual()
                    .map(|c| c.nombre.clone())
                    .unwrap_or_else(|| "la categoría".to_string()),
            },
            None => {
                if self.categorias.is_empty() {
                    return Err(
                        "Primero debes crear al menos una categoría en Catálogos.".to_string(),
                    );
                }
                let Some(categoria) = self.categoria_actual().cloned() else {
                    return Err("Debes seleccionar una categoría.".to_string());
                };
                OperacionPresupuesto::Crear(categoria)
            }
        };

        let formato = self.store.read(cx).formato_numero();
        let texto_monto = self.monto_input.read(cx).value();
        let monto = parsear_monto(&texto_monto, self.moneda.decimales, false, formato)
            .map_err(|msg| format!("Monto inválido: {}", msg))?;
        if monto <= 0 {
            return Err("El monto presupuestado debe ser mayor que cero.".to_string());
        }

        match operacion {
            OperacionPresupuesto::Editar { id, nombre_cat } => self
                .store
                .update(cx, |s, cx| s.actualizar_presupuesto(id, monto, cx))
                .map(|p| {
                    format!(
                        "Presupuesto de '{}' actualizado a {}.",
                        nombre_cat,
                        formatear_dinero(p.monto.monto, &p.monto.moneda, formato)
                    )
                })
                .map_err(|err| err.to_string()),
            OperacionPresupuesto::Crear(categoria) => {
                let ya_existia = self.presupuesto_existente_para_seleccion(cx).is_some();
                let periodo = self.periodo;
                let codigo_moneda = self.moneda.codigo.clone();

                self.store
                    .update(cx, |s, cx| {
                        s.definir_presupuesto(
                            SolicitudPresupuesto {
                                periodo,
                                categoria_id: categoria.id,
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
                                categoria.nombre,
                                importe,
                                formatear_periodo(periodo)
                            )
                        } else {
                            format!(
                                "Presupuesto de '{}' asignado en {} para {}.",
                                categoria.nombre,
                                importe,
                                formatear_periodo(periodo)
                            )
                        }
                    })
                    .map_err(|err| err.to_string())
            }
        }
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
        let categoria_sel = self.categoria_actual();

        let nota_contexto = if let (Some(_), Some(cat)) = (self.editar_id, categoria_sel) {
            format!("{} · {} · {}", cat.nombre, periodo_txt, self.moneda.codigo)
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
            } else {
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
                        desplegable_opcional(
                            "pres-categoria",
                            "Seleccionar categoría…",
                            opciones,
                            self.categoria_id,
                            |this, id| {
                                this.categoria_id = Some(id);
                                this.error = None;
                            },
                            cx,
                        ),
                        cx,
                    )
                    .into_any_element(),
                )
            }
        } else {
            None
        };

        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_3()
                    .rounded(theme.radius)
                    .bg(theme.secondary)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .min_w_0()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(nota_contexto),
                    )
                    .when_some(categoria_sel, |el, cat| el.child(tag_flujo(&cat.tipo))),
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
    abrir_dialog_formulario(
        titulo,
        ANCHO_COMPACTO,
        ALTO_COMPACTO,
        accion,
        move |window, cx| {
            cx.new(|cx| {
                PresupuestoForm::new(
                    store,
                    periodo,
                    moneda,
                    editar.as_ref(),
                    categoria_preseleccionada,
                    window,
                    cx,
                )
            })
        },
        window,
        cx,
    );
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
        move |cx| {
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

fn aviso_resultado_copia(
    resultado: ResultadoCopiaPresupuesto,
    codigo_moneda: &str,
    origen_txt: &str,
    destino_txt: &str,
) -> AvisoConfirmacion {
    match resultado {
        ResultadoCopiaPresupuesto {
            copiados: 0,
            omitidos: 0,
        } => AvisoConfirmacion::Info(format!(
            "No había partidas en {} durante {} para copiar.",
            codigo_moneda, origen_txt
        )),
        ResultadoCopiaPresupuesto {
            copiados: 0,
            omitidos,
        } => AvisoConfirmacion::Info(format!(
            "Todas las categorías de {} ({}) ya estaban definidas en {}.",
            origen_txt, omitidos, destino_txt
        )),
        ResultadoCopiaPresupuesto {
            copiados,
            omitidos: 0,
        } => AvisoConfirmacion::Exito(format!(
            "Se copiaron {} partida(s) de {} a {}.",
            copiados, origen_txt, destino_txt
        )),
        ResultadoCopiaPresupuesto { copiados, omitidos } => AvisoConfirmacion::Exito(format!(
            "Se copiaron {} partida(s) de {} a {} ({} ya existente(s) se mantuvieron).",
            copiados, origen_txt, destino_txt, omitidos
        )),
    }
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

    abrir_dialog_confirmar_accion(
        "Copiar mes anterior",
        mensaje,
        "Copiar presupuesto",
        EstiloConfirmacion::Primario,
        move |cx| {
            store
                .update(cx, |s, cx| {
                    s.copiar_presupuesto_mes(origen, destino, &codigo_moneda, cx)
                })
                .map(|r| aviso_resultado_copia(r, &codigo_moneda, &origen_txt, &destino_txt))
                .map_err(|err| err.to_string())
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn nuevo_presupuesto_inicia_sin_categoria_y_respeta_preseleccion_y_edicion(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gfp_dominio::entidades::{DireccionFlujo, PeriodoMensual};
        use gpui_kit::AppContext;
        use gpui_kit::component::Root;

        use super::PresupuestoForm;
        use crate::components::dialogs::FormularioDialog;
        use crate::test_support::abrir_store_en_memoria;

        let (_tmp, store) = abrir_store_en_memoria(cx);
        let periodo = PeriodoMensual::nuevo(2026, 12).unwrap();

        let (cop, cat_gasto_id, cat_ingreso_id) = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            let gasto = s
                .crear_categoria("Alimentación".into(), DireccionFlujo::Salida, cx)
                .unwrap();
            let ingreso = s
                .crear_categoria("Salario".into(), DireccionFlujo::Entrada, cx)
                .unwrap();
            (cop, gasto.id, ingreso.id)
        });

        cx.update(gpui_kit::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });

        // 1. Desde la cabecera inicia sin categoría seleccionada y exige elegir una.
        let presupuesto_creado = cx.update(|window, cx| {
            let form = cx.new(|cx| {
                PresupuestoForm::new(store.clone(), periodo, cop.clone(), None, None, window, cx)
            });
            form.update(cx, |f, cx| {
                assert_eq!(f.categoria_id, None);
                f.monto_input.update(cx, |input, cx| {
                    input.replace_all("400000", window, cx);
                });
                assert!(f.guardar(cx).unwrap_err().contains("categoría"));

                f.categoria_id = Some(cat_gasto_id);
                assert!(f.guardar(cx).is_ok());
            });
            store.read(cx).presupuestos()[0].clone()
        });

        assert_eq!(presupuesto_creado.categoria_id, cat_gasto_id);
        assert_eq!(presupuesto_creado.monto.monto, 400_000);

        // 2. Desde una fila concreta respeta la categoría preseleccionada.
        cx.update(|window, cx| {
            let form = cx.new(|cx| {
                PresupuestoForm::new(
                    store.clone(),
                    periodo,
                    cop.clone(),
                    None,
                    Some(cat_ingreso_id),
                    window,
                    cx,
                )
            });
            form.read_with(cx, |f, _| {
                assert_eq!(f.categoria_id, Some(cat_ingreso_id));
            });
        });

        // 3. Al editar conserva la categoría y permite actualizar el monto.
        cx.update(|window, cx| {
            let form = cx.new(|cx| {
                PresupuestoForm::new(
                    store.clone(),
                    periodo,
                    cop.clone(),
                    Some(&presupuesto_creado),
                    None,
                    window,
                    cx,
                )
            });
            form.update(cx, |f, cx| {
                assert_eq!(f.categoria_id, Some(cat_gasto_id));
                f.monto_input.update(cx, |input, cx| {
                    input.replace_all("550000", window, cx);
                });
                assert!(f.guardar(cx).is_ok());
            });
        });

        store.read_with(cx, |s, _| {
            assert_eq!(s.presupuestos()[0].monto.monto, 550_000);
        });
    }
}
