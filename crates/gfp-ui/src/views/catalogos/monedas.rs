use gfp_dominio::entidades::Moneda;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    ALTO_COMPACTO, ANCHO_COMPACTO, FormularioDialog, abrir_dialog_confirmar,
    abrir_dialog_formulario,
};
use crate::components::form::{error_banner, form_field};
use crate::components::{EmptyState, InputOpticoExt, RowActions};
use crate::store::AppStore;

pub struct MonedaForm {
    store: Entity<AppStore>,
    editar_codigo: Option<String>,
    moneda_en_uso: bool,
    codigo_input: Entity<InputState>,
    decimales_input: Entity<InputState>,
    error: Option<String>,
}

impl MonedaForm {
    pub fn new(
        store: Entity<AppStore>,
        inicial: Option<&Moneda>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editar_codigo = inicial.map(|m| m.codigo.clone());
        let moneda_en_uso = editar_codigo
            .as_deref()
            .is_some_and(|codigo| store.read(cx).moneda_en_uso(codigo));
        let decimales_inicial = inicial
            .map(|m| m.decimales.to_string())
            .unwrap_or_else(|| "2".to_string());

        let codigo_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("Ej. USD, COP, EUR");
            if let Some(codigo) = &editar_codigo {
                state = state.default_value(codigo.clone());
            }
            state
        });

        let decimales_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Ej. 2 o 0")
                .default_value(decimales_inicial)
        });

        Self {
            store,
            editar_codigo,
            moneda_en_uso,
            codigo_input,
            decimales_input,
            error: None,
        }
    }
}

impl FormularioDialog for MonedaForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let codigo_raw = self.codigo_input.read(cx).value().trim().to_uppercase();
        if self.editar_codigo.is_none() && codigo_raw.is_empty() {
            return Err("El código de la moneda es obligatorio.".to_string());
        }

        let decimales_raw = self.decimales_input.read(cx).value().trim().to_string();
        let decimales: u8 = match decimales_raw.parse::<u8>() {
            Ok(d) if d <= 8 => d,
            _ => return Err("Los decimales deben ser un número entero entre 0 y 8.".to_string()),
        };

        let editar_codigo = self.editar_codigo.clone();
        let resultado = self.store.update(cx, |s, cx| match &editar_codigo {
            Some(codigo) => s.actualizar_moneda(codigo, decimales, cx),
            None => s.crear_moneda(codigo_raw.clone(), decimales, cx),
        });

        resultado
            .map(|moneda| {
                if editar_codigo.is_some() {
                    format!("Moneda '{}' actualizada.", moneda.codigo)
                } else {
                    format!("Moneda '{}' creada.", moneda.codigo)
                }
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for MonedaForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editando = self.editar_codigo.is_some();
        let bloqueada = self.moneda_en_uso;
        let theme = cx.theme();

        v_flex()
            .gap_3()
            .child(crate::components::form::fila_campos(
                form_field(
                    "Código ISO",
                    Input::new(&self.codigo_input)
                        .disabled(editando)
                        .centrado_optico(window, cx),
                    cx,
                ),
                form_field(
                    "Decimales (0 a 8)",
                    Input::new(&self.decimales_input)
                        .disabled(bloqueada)
                        .centrado_optico(window, cx),
                    cx,
                ),
            ))
            .when(bloqueada, |el| {
                el.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("No se pueden modificar los decimales porque esta moneda está en uso por una o más cuentas."),
                )
            })
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

pub fn abrir_dialog_moneda(
    store: Entity<AppStore>,
    editar: Option<Moneda>,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = if editar.is_some() {
        "Editar moneda"
    } else {
        "Nueva moneda"
    };
    let accion = if editar.is_some() {
        "Guardar cambios"
    } else {
        "Crear moneda"
    };
    abrir_dialog_formulario(
        titulo,
        ANCHO_COMPACTO,
        ALTO_COMPACTO,
        accion,
        move |window, cx| cx.new(|cx| MonedaForm::new(store, editar.as_ref(), window, cx)),
        window,
        cx,
    );
}

pub fn abrir_dialog_eliminar_moneda(
    store: Entity<AppStore>,
    moneda: Moneda,
    window: &mut Window,
    cx: &mut App,
) {
    let codigo = moneda.codigo;
    let mensaje = format!(
        "¿Seguro que deseas eliminar la moneda '{}'? Solo se puede eliminar si no está en uso por ninguna cuenta.",
        codigo
    );

    abrir_dialog_confirmar(
        "Eliminar moneda",
        mensaje,
        "Eliminar",
        move |cx| {
            store
                .update(cx, |s, cx| s.eliminar_moneda(&codigo, cx))
                .map(|_| format!("Moneda '{}' eliminada.", codigo))
                .map_err(|err| err.to_string())
        },
        window,
        cx,
    );
}

pub fn render_lista_monedas(store: Entity<AppStore>, monedas: Vec<Moneda>, cx: &App) -> AnyElement {
    if monedas.is_empty() {
        return EmptyState::new(
            "Aún no hay monedas registradas. Usa 'Nueva moneda' para crear la primera.",
        )
        .into_any_element();
    }

    let theme = cx.theme();

    v_flex()
        .flex_1()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .overflow_y_scrollbar()
        .children(monedas.into_iter().enumerate().map(|(idx, moneda)| {
            let moneda_editar = moneda.clone();
            let moneda_eliminar = moneda.clone();
            let store_editar = store.clone();
            let store_eliminar = store.clone();

            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .px_4()
                .py_3()
                .hover(|el| el.bg(theme.secondary))
                .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
                .child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(theme.foreground)
                                .child(moneda.codigo),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} decimales", moneda.decimales)),
                        ),
                )
                .child(
                    RowActions::new("mon", idx)
                        .on_edit(move |window, cx| {
                            abrir_dialog_moneda(
                                store_editar.clone(),
                                Some(moneda_editar.clone()),
                                window,
                                cx,
                            );
                        })
                        .on_delete(move |window, cx| {
                            abrir_dialog_eliminar_moneda(
                                store_eliminar.clone(),
                                moneda_eliminar.clone(),
                                window,
                                cx,
                            );
                        }),
                )
        }))
        .into_any_element()
}
