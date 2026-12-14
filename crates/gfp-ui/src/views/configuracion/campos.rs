use std::path::PathBuf;
use std::rc::Rc;

use gfp_config::Configuracion;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem};
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::sesion::SesionConfiguracion;

/// Ancho máximo del desplegable en layout horizontal para evitar desbordes con fuentes grandes.
fn max_ancho_selector(window: &Window) -> Pixels {
    let rem = window.rem_size();
    let viewport = window.viewport_size();
    let dialogo = rems(57.)
        .to_pixels(rem)
        .min((viewport.width - rem * 3.).max(px(0.)));
    let sidebar = rems(13.5)
        .to_pixels(rem)
        .min((dialogo * 0.34).max(px(120.)));
    let panel_derecho = (dialogo - sidebar - rem * 4.).max(px(160.));
    (panel_derecho * 0.38).min(rems(16.).to_pixels(rem))
}

/// Los controles comparten una sesión y se restablecen a los valores de apertura.
pub(super) struct Campos {
    pub inicial: Configuracion,
    pub sesion: Entity<SesionConfiguracion>,
}

impl Campos {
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
        // Las claves son locales al selector. Una fuente llamada «Sistema»
        // no debe confundirse con la opción sin familia explícita.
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
        let sesion_reset = self.sesion.clone();
        let inicial_dirty = valor_inicial.clone();
        let inicial_reset = valor_inicial;
        let actualizar = Rc::new(self.escritor(escribir));
        let entradas_render = Rc::clone(&entradas);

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
                .when(!vertical, |this| this.max_w(max_ancho_selector(window)))
                .accessibility_label(format!("{titulo}: {etiqueta_actual}"))
                .tooltip(etiqueta_actual.clone())
                .label(etiqueta_actual)
                .dropdown_caret(true)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, window, _| {
                    let max_h = (window.viewport_size().height * 0.45)
                        .min(rems(15.).to_pixels(window.rem_size()));
                    menu = menu.max_h(max_h).scrollable(true);
                    for (valor, etiqueta) in entradas_menu.iter() {
                        let seleccionado = *valor == actual;
                        let valor = valor.clone();
                        let actualizar = Rc::clone(&actualizar_menu);
                        menu = menu.item(
                            PopupMenuItem::new(etiqueta.clone())
                                .checked(seleccionado)
                                .on_click(move |_, _, cx| {
                                    actualizar(valor.clone(), cx);
                                }),
                        );
                    }
                    menu
                })
        })
        .on_reset(
            move |cx| leer(sesion_dirty.read(cx).borrador()) != inicial_dirty,
            move |_, cx| {
                sesion_reset.update(cx, |s, cx| {
                    s.actualizar(|cfg| escribir(cfg, inicial_reset.clone()), cx);
                });
            },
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
