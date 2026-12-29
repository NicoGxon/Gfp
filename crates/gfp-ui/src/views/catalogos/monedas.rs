use gfp_dominio::entidades::Moneda;
use gpui_kit::component::input::InputState;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::dialogs::{
    ALTO_COMPACTO, ANCHO_COMPACTO, FormularioDialog, abrir_dialog_confirmar,
    abrir_dialog_formulario,
};
use crate::components::form::{error_banner, form_field};
use crate::components::{EmptyState, Entrada, RowActions};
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editando = self.editar_codigo.is_some();
        let bloqueada = self.moneda_en_uso;
        let theme = cx.theme();

        v_flex()
            .gap_3()
            .child(crate::components::form::fila_campos(
                form_field(
                    "Código ISO",
                    Entrada::new(&self.codigo_input).disabled(editando),
                    cx,
                ),
                form_field(
                    "Decimales (0 a 8)",
                    Entrada::new(&self.decimales_input).disabled(bloqueada),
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

            let codigo_selector = moneda.codigo.clone();
            h_flex()
                .debug_selector(move || format!("mon-row-{codigo_selector}"))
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

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{NuevaCuenta, TipoCuenta};
    use gpui_kit::{AppContext, TestAppContext};

    use super::MonedaForm;
    use crate::components::dialogs::FormularioDialog;
    use crate::test_support::{abrir_store_en_memoria, abrir_ventana_prueba};

    #[gpui_kit::test]
    fn moneda_form_normaliza_codigo_valida_decimales_y_edita(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        let cx = abrir_ventana_prueba(cx);

        let eur = cx.update(|window, cx| {
            let form = cx.new(|cx| MonedaForm::new(store.clone(), None, window, cx));
            form.update(cx, |f, cx| {
                // Código vacío -> error obligatorio.
                assert!(f.guardar(cx).unwrap_err().contains("código"));

                // Decimales fuera de rango o no numéricos -> error de validación.
                f.codigo_input
                    .update(cx, |i, cx| i.replace_all("  eur ", window, cx));
                for invalido in ["", "abc", "9", "-1"] {
                    f.decimales_input
                        .update(cx, |i, cx| i.replace_all(invalido, window, cx));
                    assert!(
                        f.guardar(cx).unwrap_err().contains("0 y 8"),
                        "valor={invalido}"
                    );
                }

                // Creación válida normaliza el código a mayúsculas.
                f.decimales_input
                    .update(cx, |i, cx| i.replace_all("2", window, cx));
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("EUR"));
            });
            store.read(cx).monedas()[0].clone()
        });
        assert_eq!(eur.codigo, "EUR");
        assert_eq!(eur.decimales, 2);

        // Edición de moneda sin uso permite actualizar decimales.
        cx.update(|window, cx| {
            let form = cx.new(|cx| MonedaForm::new(store.clone(), Some(&eur), window, cx));
            form.update(cx, |f, cx| {
                assert!(!f.moneda_en_uso);
                assert_eq!(f.editar_codigo.as_deref(), Some("EUR"));
                f.decimales_input
                    .update(cx, |i, cx| i.replace_all("4", window, cx));
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("actualizada"));
            });
        });
        store.read_with(cx, |s, _| {
            assert_eq!(s.monedas()[0].decimales, 4);
        });
    }

    #[gpui_kit::test]
    fn moneda_en_uso_detecta_bloqueo_y_rechaza_cambio_de_decimales(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        let cop = store.update(cx, |s, cx| {
            let cop = s.crear_moneda("COP".into(), 0, cx).unwrap();
            s.crear_cuenta(
                NuevaCuenta {
                    nombre: "Banco".into(),
                    tipo: TipoCuenta::Banco,
                    moneda: cop.clone(),
                    saldo: 100_000,
                },
                cx,
            )
            .unwrap();
            cop
        });

        let cx = abrir_ventana_prueba(cx);
        cx.update(|window, cx| {
            let form = cx.new(|cx| MonedaForm::new(store.clone(), Some(&cop), window, cx));
            form.update(cx, |f, cx| {
                assert!(f.moneda_en_uso);
                f.decimales_input
                    .update(cx, |i, cx| i.replace_all("2", window, cx));
                assert!(f.guardar(cx).is_err());
            });
        });

        store.read_with(cx, |s, _| {
            assert_eq!(s.monedas()[0].decimales, 0);
        });
    }
}
