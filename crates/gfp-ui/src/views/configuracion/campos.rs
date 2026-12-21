use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gfp_config::Configuracion;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::ButtonEtiquetaExt;
use crate::components::escala::altura_maxima_menu;
use crate::store::AppStore;

use super::geometria::GeometriaConfiguracion;
use super::sesion::{aplicar_preferencia_en_ventana, configuracion_visible};

type CallbackConfirmar = Box<dyn Fn(&mut Window, &mut App)>;

/// Permite que campos con edición pendiente normalicen y apliquen su valor al cerrar.
#[derive(Clone, Default)]
pub(super) struct Confirmadores {
    callbacks: Rc<RefCell<Vec<CallbackConfirmar>>>,
}

impl Confirmadores {
    pub fn registrar(&self, callback: impl Fn(&mut Window, &mut App) + 'static) {
        self.callbacks.borrow_mut().push(Box::new(callback));
    }

    pub fn confirmar_todos(&self, window: &mut Window, cx: &mut App) {
        let callbacks = self.callbacks.borrow();
        for confirmar in callbacks.iter() {
            confirmar(window, cx);
        }
    }
}

struct GrupoSelector<T> {
    titulo: Option<SharedString>,
    entradas: Vec<(T, SharedString)>,
}

/// Los controles operan sobre el store y pueden restablecerse a los valores de apertura.
pub(super) struct Campos {
    pub inicial: Configuracion,
    pub store: Entity<AppStore>,
    confirmadores: Confirmadores,
}

impl Campos {
    pub fn new(inicial: Configuracion, store: Entity<AppStore>) -> Self {
        Self {
            inicial,
            store,
            confirmadores: Confirmadores::default(),
        }
    }

    pub fn al_confirmar(&self, callback: impl Fn(&mut Window, &mut App) + 'static) {
        self.confirmadores.registrar(callback);
    }

    pub fn confirmadores(&self) -> Confirmadores {
        self.confirmadores.clone()
    }

    fn escritor<T: 'static>(
        &self,
        escribir: fn(&mut Configuracion, T),
    ) -> impl Fn(T, &mut Window, &mut App) + use<T> {
        let store = self.store.clone();
        move |valor, window, cx| {
            aplicar_preferencia_en_ventana(&store, |config| escribir(config, valor), window, cx);
        }
    }

    pub fn selector<T: PartialEq + Clone + 'static>(
        &self,
        titulo: &'static str,
        opciones: impl IntoIterator<Item = (T, impl Into<SharedString>)>,
        leer: fn(&Configuracion) -> T,
        escribir: fn(&mut Configuracion, T),
    ) -> SettingItem {
        let entradas = opciones
            .into_iter()
            .map(|(valor, etiqueta)| (valor, etiqueta.into()))
            .collect();
        self.selector_con_grupos(
            titulo,
            vec![GrupoSelector {
                titulo: None,
                entradas,
            }],
            None,
            leer,
            escribir,
        )
    }

    pub fn selector_con_palabras<T: PartialEq + Clone + 'static>(
        &self,
        titulo: &'static str,
        opciones: impl IntoIterator<Item = (T, impl Into<SharedString>)>,
        palabras: &[&'static str],
        leer: fn(&Configuracion) -> T,
        escribir: fn(&mut Configuracion, T),
    ) -> SettingItem {
        let entradas = opciones
            .into_iter()
            .map(|(valor, etiqueta)| (valor, etiqueta.into()))
            .collect();
        self.selector_con_grupos(
            titulo,
            vec![GrupoSelector {
                titulo: None,
                entradas,
            }],
            Some(palabras.iter().copied().map(SharedString::from).collect()),
            leer,
            escribir,
        )
    }

    pub fn selector_agrupado<T, E, G>(
        &self,
        titulo: &'static str,
        grupos: G,
        leer: fn(&Configuracion) -> T,
        escribir: fn(&mut Configuracion, T),
    ) -> SettingItem
    where
        T: PartialEq + Clone + 'static,
        E: Into<SharedString>,
        G: IntoIterator<Item = (&'static str, Vec<(T, E)>)>,
    {
        let grupos = grupos
            .into_iter()
            .filter(|(_, opciones)| !opciones.is_empty())
            .map(|(encabezado, opciones)| GrupoSelector {
                titulo: Some(encabezado.into()),
                entradas: opciones
                    .into_iter()
                    .map(|(valor, etiqueta)| (valor, etiqueta.into()))
                    .collect(),
            })
            .collect();
        self.selector_con_grupos(titulo, grupos, None, leer, escribir)
    }

    fn selector_con_grupos<T: PartialEq + Clone + 'static>(
        &self,
        titulo: &'static str,
        grupos: Vec<GrupoSelector<T>>,
        palabras_clave: Option<Vec<SharedString>>,
        leer: fn(&Configuracion) -> T,
        escribir: fn(&mut Configuracion, T),
    ) -> SettingItem {
        // Las opciones se comparan por valor, no por etiqueta visible.
        let grupos: Rc<Vec<GrupoSelector<T>>> = Rc::new(grupos);
        let etiquetas = palabras_clave.unwrap_or_else(|| {
            grupos
                .iter()
                .flat_map(|grupo| {
                    grupo
                        .titulo
                        .iter()
                        .cloned()
                        .chain(grupo.entradas.iter().map(|(_, texto)| texto.clone()))
                })
                .collect()
        });
        let valor_inicial = leer(&self.inicial);

        let store_render = self.store.clone();
        let store_dirty = self.store.clone();
        let actualizar = Rc::new(self.escritor(escribir));
        let actualizar_reset = Rc::clone(&actualizar);
        let grupos_render = Rc::clone(&grupos);
        let inicial_dirty = valor_inicial.clone();

        let campo = SettingField::render(move |options, window, cx| {
            let visible = configuracion_visible(store_render.read(cx).configuracion(), cx);
            let actual = leer(&visible);
            let etiqueta_actual = grupos_render
                .iter()
                .flat_map(|grupo| grupo.entradas.iter())
                .find(|(valor, _)| *valor == actual)
                .map(|(_, texto)| texto.clone())
                .unwrap_or_else(|| "Sin selección".into());

            let grupos_menu = Rc::clone(&grupos_render);
            let actualizar_menu = Rc::clone(&actualizar);
            let vertical = options.layout() == Axis::Vertical;

            Button::new(SharedString::from(format!("cfg-sel-{titulo}")))
                .debug_selector(move || format!("cfg-sel-{titulo}"))
                .outline()
                .with_size(options.size())
                .disabled(options.is_disabled())
                .when(vertical, |this| this.w_full())
                .when(!vertical, |this| {
                    this.max_w(GeometriaConfiguracion::desde_ventana(window).max_ancho_selector)
                })
                .tooltip(etiqueta_actual.clone())
                .etiqueta_con_tamano(etiqueta_actual.clone(), options.size())
                .accessibility_label(format!("{titulo}: {etiqueta_actual}"))
                .dropdown_caret(true)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _| {
                    construir_menu_selector(menu, window, &grupos_menu, &actual, &actualizar_menu)
                })
        })
        .on_reset(
            move |cx| {
                let visible = configuracion_visible(store_dirty.read(cx).configuracion(), cx);
                leer(&visible) != inicial_dirty
            },
            move |window, cx| actualizar_reset(valor_inicial.clone(), window, cx),
        );

        SettingItem::new(titulo, campo).keywords(etiquetas)
    }

    pub fn interruptor(
        &self,
        titulo: &'static str,
        leer: fn(&Configuracion) -> bool,
        escribir: fn(&mut Configuracion, bool),
    ) -> SettingItem {
        let valor_inicial = leer(&self.inicial);
        let store_render = self.store.clone();
        let store_dirty = self.store.clone();
        let actualizar = Rc::new(self.escritor(escribir));
        let actualizar_reset = Rc::clone(&actualizar);

        let campo = SettingField::render(move |options, _, cx| {
            let actual = leer(store_render.read(cx).configuracion());
            let actualizar_click = Rc::clone(&actualizar);
            Switch::new(SharedString::from(format!("cfg-sw-{titulo}")))
                .accessibility_label(titulo)
                .checked(actual)
                .disabled(options.is_disabled())
                .with_size(options.size())
                .on_click(move |checked, window, cx| {
                    actualizar_click(*checked, window, cx);
                })
        })
        .on_reset(
            move |cx| leer(store_dirty.read(cx).configuracion()) != valor_inicial,
            move |window, cx| actualizar_reset(valor_inicial, window, cx),
        );

        SettingItem::new(titulo, campo)
    }
}

fn construir_menu_selector<T: PartialEq + Clone + 'static>(
    mut menu: PopupMenu,
    window: &Window,
    grupos: &[GrupoSelector<T>],
    actual: &T,
    actualizar: &Rc<impl Fn(T, &mut Window, &mut App) + 'static>,
) -> PopupMenu {
    let tope = if grupos.len() > 1 {
        rems(18.)
    } else {
        rems(15.)
    };
    menu = menu
        .max_h(altura_maxima_menu(window, tope))
        .scrollable(true);
    for (indice, grupo) in grupos.iter().enumerate() {
        if indice > 0 {
            menu = menu.separator();
        }
        if let Some(titulo) = &grupo.titulo {
            menu = menu.label(titulo.clone());
        }
        for (valor, etiqueta) in &grupo.entradas {
            let seleccionado = valor == actual;
            let valor = valor.clone();
            let actualizar = Rc::clone(actualizar);
            menu = menu.item(
                PopupMenuItem::new(etiqueta.clone())
                    .checked(seleccionado)
                    .on_click(move |_, window, cx| actualizar(valor.clone(), window, cx)),
            );
        }
    }
    menu
}

/// El buscador de GPUI solo indexa los campos, no los títulos de navegación.
pub(super) fn grupo(
    titulo: &'static str,
    palabras: &[&'static str],
    campos: impl IntoIterator<Item = SettingItem>,
) -> SettingGroup {
    SettingGroup::new()
        .title(titulo)
        .items(campos.into_iter().map(|mut campo| {
            match &mut campo {
                SettingItem::Item { keywords, .. } | SettingItem::Element { keywords, .. } => {
                    keywords.push(titulo.into());
                    keywords.extend(palabras.iter().copied().map(SharedString::from));
                }
            }
            campo
        }))
}

pub(super) fn abrir_carpeta(titulo: &'static str, ruta: PathBuf) -> SettingItem {
    SettingItem::new(
        titulo,
        SettingField::render(move |_, _, _| {
            let ruta = ruta.clone();
            Button::new(SharedString::from(format!("abrir-carpeta-{titulo}")))
                .outline()
                .small()
                .icon(IconName::FolderOpen)
                .etiqueta("Abrir carpeta")
                .on_click(move |_, _, cx| cx.open_with_system(&ruta))
        }),
    )
}
