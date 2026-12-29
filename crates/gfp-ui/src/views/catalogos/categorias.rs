use gfp_dominio::entidades::{Categoria, CategoriaId, DireccionFlujo};
use gpui_kit::component::input::InputState;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::badges::tag_flujo;
use crate::components::dialogs::{
    ALTO_COMPACTO, ANCHO_COMPACTO, FormularioDialog, abrir_dialog_confirmar,
    abrir_dialog_formulario,
};
use crate::components::form::{error_banner, form_field};
use crate::components::{EmptyState, Entrada, RowActions};
use crate::store::AppStore;
use crate::views::selector_flujo;

pub struct CategoriaForm {
    store: Entity<AppStore>,
    editar_id: Option<CategoriaId>,
    nombre_input: Entity<InputState>,
    tipo: DireccionFlujo,
    error: Option<String>,
}

impl CategoriaForm {
    pub fn new(
        store: Entity<AppStore>,
        inicial: Option<&Categoria>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editar_id = inicial.map(|c| c.id);
        let nombre_inicial = inicial.map(|c| c.nombre.clone()).unwrap_or_default();
        let tipo_inicial = inicial
            .map(|c| c.tipo.clone())
            .unwrap_or(DireccionFlujo::Salida);

        let nombre_input = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx).placeholder("Ej. Salario, Alimentación, Transporte");
            if !nombre_inicial.is_empty() {
                state = state.default_value(nombre_inicial);
            }
            state
        });

        Self {
            store,
            editar_id,
            nombre_input,
            tipo: tipo_inicial,
            error: None,
        }
    }
}

impl FormularioDialog for CategoriaForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let nombre = self.nombre_input.read(cx).value().trim().to_string();
        if nombre.is_empty() {
            return Err("El nombre de la categoría es obligatorio.".to_string());
        }

        let tipo = self.tipo.clone();
        let editar_id = self.editar_id;
        let resultado = self.store.update(cx, |s, cx| match editar_id {
            Some(id) => s.actualizar_categoria(id, nombre, tipo, cx),
            None => s.crear_categoria(nombre, tipo, cx),
        });

        resultado
            .map(|cat| {
                if editar_id.is_some() {
                    format!("Categoría '{}' actualizada.", cat.nombre)
                } else {
                    format!("Categoría '{}' creada.", cat.nombre)
                }
            })
            .map_err(|err| err.to_string())
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for CategoriaForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(form_field(
                "Nombre",
                Entrada::new(&self.nombre_input),
                cx,
            ))
            .child(form_field(
                "Tipo de flujo",
                selector_flujo(
                    "cat-tipo",
                    &self.tipo,
                    |this, tipo, cx| {
                        if this.tipo != tipo {
                            this.tipo = tipo;
                            cx.notify();
                        }
                    },
                    cx,
                ),
                cx,
            ))
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

pub fn abrir_dialog_categoria(
    store: Entity<AppStore>,
    editar: Option<Categoria>,
    window: &mut Window,
    cx: &mut App,
) {
    let titulo = if editar.is_some() {
        "Editar categoría"
    } else {
        "Nueva categoría"
    };
    let accion = if editar.is_some() {
        "Guardar cambios"
    } else {
        "Crear categoría"
    };
    abrir_dialog_formulario(
        titulo,
        ANCHO_COMPACTO,
        ALTO_COMPACTO,
        accion,
        move |window, cx| cx.new(|cx| CategoriaForm::new(store, editar.as_ref(), window, cx)),
        window,
        cx,
    );
}

pub fn abrir_dialog_eliminar_categoria(
    store: Entity<AppStore>,
    categoria: Categoria,
    window: &mut Window,
    cx: &mut App,
) {
    let id = categoria.id;
    let nombre = categoria.nombre;
    let mensaje = format!(
        "¿Seguro que deseas eliminar la categoría '{}'? Esta acción no se puede deshacer.",
        nombre
    );

    abrir_dialog_confirmar(
        "Eliminar categoría",
        mensaje,
        "Eliminar",
        move |cx| {
            store
                .update(cx, |s, cx| s.eliminar_categoria(id, cx))
                .map(|_| format!("Categoría '{}' eliminada.", nombre))
                .map_err(|err| err.to_string())
        },
        window,
        cx,
    );
}

pub fn render_lista_categorias(
    store: Entity<AppStore>,
    categorias: Vec<Categoria>,
    cx: &App,
) -> AnyElement {
    if categorias.is_empty() {
        return EmptyState::new(
            "Aún no hay categorías registradas. Usa 'Nueva categoría' para crear la primera.",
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
        .children(categorias.into_iter().enumerate().map(|(idx, cat)| {
            let cat_editar = cat.clone();
            let cat_eliminar = cat.clone();
            let store_editar = store.clone();
            let store_eliminar = store.clone();

            let cat_id_selector = cat.id.0;
            h_flex()
                .debug_selector(move || format!("cat-row-{cat_id_selector}"))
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
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("#{}", cat.id)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(theme.foreground)
                                .child(cat.nombre),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(tag_flujo(&cat.tipo))
                        .child(
                            RowActions::new("cat", cat.id.0 as usize)
                                .on_edit(move |window, cx| {
                                    abrir_dialog_categoria(
                                        store_editar.clone(),
                                        Some(cat_editar.clone()),
                                        window,
                                        cx,
                                    );
                                })
                                .on_delete(move |window, cx| {
                                    abrir_dialog_eliminar_categoria(
                                        store_eliminar.clone(),
                                        cat_eliminar.clone(),
                                        window,
                                        cx,
                                    );
                                }),
                        ),
                )
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::DireccionFlujo;
    use gpui_kit::{AppContext, TestAppContext};

    use super::CategoriaForm;
    use crate::components::dialogs::FormularioDialog;
    use crate::test_support::{abrir_store_en_memoria, abrir_ventana_prueba};

    #[gpui_kit::test]
    fn categoria_form_crea_edita_y_rechaza_nombre_vacio(cx: &mut TestAppContext) {
        let (_tmp, store) = abrir_store_en_memoria(cx);
        let cx = abrir_ventana_prueba(cx);

        let mercado = cx.update(|window, cx| {
            let form = cx.new(|cx| CategoriaForm::new(store.clone(), None, window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.tipo, DireccionFlujo::Salida);

                // Nombre vacío o solo espacios -> error.
                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("   ", window, cx));
                assert!(f.guardar(cx).unwrap_err().contains("nombre"));

                // Crear categoría de gasto recortando espacios.
                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("  Mercado  ", window, cx));
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("Mercado"));
            });
            store.read(cx).categorias()[0].clone()
        });
        assert_eq!(mercado.nombre, "Mercado");
        assert_eq!(mercado.tipo, DireccionFlujo::Salida);

        // Editar conserva nombre/tipo iniciales y persiste cambios de ambos.
        cx.update(|window, cx| {
            let form = cx.new(|cx| CategoriaForm::new(store.clone(), Some(&mercado), window, cx));
            form.update(cx, |f, cx| {
                assert_eq!(f.editar_id, Some(mercado.id));
                assert_eq!(f.nombre_input.read(cx).value(), "Mercado");
                assert_eq!(f.tipo, DireccionFlujo::Salida);

                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("Bonificaciones", window, cx));
                f.tipo = DireccionFlujo::Entrada;
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("actualizada"));
            });
        });

        store.read_with(cx, |s, _| {
            let actualizada = &s.categorias()[0];
            assert_eq!(actualizada.nombre, "Bonificaciones");
            assert_eq!(actualizada.tipo, DireccionFlujo::Entrada);
        });
    }
}
