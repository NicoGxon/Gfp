use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gfp_config::Configuracion;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem};
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::escala::altura_maxima_menu;

use super::geometria::GeometriaConfiguracion;
use super::sesion::SesionConfiguracion;

type CallbackConfirmar = Box<dyn Fn(&mut Window, &mut App)>;

/// Permite que campos con edición pendiente normalicen su valor justo antes de guardar.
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

/// Los controles comparten una sesión y se restablecen a los valores de apertura.
pub(super) struct Campos {
    pub inicial: Configuracion,
    pub sesion: Entity<SesionConfiguracion>,
    confirmadores: Confirmadores,
}

impl Campos {
    pub fn new(inicial: Configuracion, sesion: Entity<SesionConfiguracion>) -> Self {
        Self {
            inicial,
            sesion,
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
    ) -> impl Fn(T, &mut App) + use<T> {
        let sesion = self.sesion.clone();
        move |valor, cx| {
            sesion.update(cx, |s, cx| {
                s.actualizar(|config| escribir(config, valor), cx)
            });
        }
    }

    pub fn selector<T: PartialEq + Clone + 'static>(
        &self,
        titulo: &'static str,
        opciones: impl IntoIterator<Item = (T, impl Into<SharedString>)>,
        leer: fn(&Configuracion) -> T,
        escribir: fn(&mut Configuracion, T),
    ) -> SettingItem {
        // Las opciones se comparan por valor, no por etiqueta visible.
        let entradas: Rc<Vec<(T, SharedString)>> = Rc::new(
            opciones
                .into_iter()
                .map(|(valor, etiqueta)| (valor, etiqueta.into()))
                .collect(),
        );
        let etiquetas: Vec<_> = entradas.iter().map(|(_, texto)| texto.clone()).collect();
        let valor_inicial = leer(&self.inicial);

        let sesion_render = self.sesion.clone();
        let sesion_dirty = self.sesion.clone();
        let actualizar = Rc::new(self.escritor(escribir));
        let actualizar_reset = Rc::clone(&actualizar);
        let entradas_render = Rc::clone(&entradas);
        let inicial_dirty = valor_inicial.clone();

        let campo = SettingField::render(move |options, window, cx| {
            let actual = leer(sesion_render.read(cx).borrador());
            let etiqueta_actual = entradas_render
                .iter()
                .find(|(valor, _)| *valor == actual)
                .map(|(_, texto)| texto.clone())
                .unwrap_or_else(|| "Sin selección".into());

            let entradas_menu = Rc::clone(&entradas_render);
            let actualizar_menu = Rc::clone(&actualizar);
            let vertical = options.layout() == Axis::Vertical;

            Button::new(SharedString::from(format!("cfg-sel-{titulo}")))
                .outline()
                .with_size(options.size())
                .disabled(options.is_disabled())
                .when(vertical, |this| this.w_full())
                .when(!vertical, |this| {
                    this.max_w(GeometriaConfiguracion::desde_ventana(window).max_ancho_selector)
                })
                .accessibility_label(format!("{titulo}: {etiqueta_actual}"))
                .tooltip(etiqueta_actual.clone())
                .label(etiqueta_actual)
                .dropdown_caret(true)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _| {
                    construir_menu_selector(menu, window, &entradas_menu, &actual, &actualizar_menu)
                })
        })
        .on_reset(
            move |cx| leer(sesion_dirty.read(cx).borrador()) != inicial_dirty,
            move |_, cx| actualizar_reset(valor_inicial.clone(), cx),
        );

        SettingItem::new(titulo, campo).keywords(etiquetas)
    }

    pub fn interruptor(
        &self,
        titulo: &'static str,
        leer: fn(&Configuracion) -> bool,
        escribir: fn(&mut Configuracion, bool),
    ) -> SettingItem {
        let sesion = self.sesion.clone();
        SettingItem::new(
            titulo,
            SettingField::switch(
                move |cx| leer(sesion.read(cx).borrador()),
                self.escritor(escribir),
            )
            .default_value(leer(&self.inicial)),
        )
    }
}

fn construir_menu_selector<T: PartialEq + Clone + 'static>(
    mut menu: PopupMenu,
    window: &Window,
    entradas: &[(T, SharedString)],
    actual: &T,
    actualizar: &Rc<impl Fn(T, &mut App) + 'static>,
) -> PopupMenu {
    menu = menu
        .max_h(altura_maxima_menu(window, rems(15.)))
        .scrollable(true);
    for (valor, etiqueta) in entradas {
        let seleccionado = valor == actual;
        let valor = valor.clone();
        let actualizar = Rc::clone(actualizar);
        menu = menu.item(
            PopupMenuItem::new(etiqueta.clone())
                .checked(seleccionado)
                .on_click(move |_, _, cx| actualizar(valor.clone(), cx)),
        );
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
                .label("Abrir carpeta")
                .on_click(move |_, _, cx| cx.open_with_system(&ruta))
        }),
    )
}
