use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::setting::{SettingField, SettingItem};
use gpui_kit::*;

use super::preferencias::Preferencias;

/// Enlaza los controles al borrador y permite restablecer cada página a
/// los valores que tenía al abrir el diálogo.
pub(super) struct Campos {
    inicial: Preferencias,
    borrador: Entity<Preferencias>,
}

impl Campos {
    pub fn new(inicial: Preferencias, cx: &mut App) -> Self {
        Self {
            borrador: cx.new(|_| inicial.clone()),
            inicial,
        }
    }

    pub fn selector<T: PartialEq + Clone + 'static>(
        &self,
        titulo: &'static str,
        opciones: impl IntoIterator<Item = (T, impl Into<SharedString>)>,
        leer: fn(&Preferencias) -> T,
        escribir: fn(&mut Preferencias, T),
    ) -> SettingItem {
        // GPUI usa cadenas como claves. La traducción a valores tipados queda
        // limitada a este adaptador, incluso para el catálogo de monedas.
        let opciones: Vec<_> = opciones
            .into_iter()
            .map(|(v, texto)| (v, texto.into()))
            .collect();
        let etiquetas: Vec<_> = opciones.iter().map(|(_, texto)| texto.clone()).collect();
        let opciones = Rc::new(opciones);
        let lectura = opciones.clone();
        let etiqueta = move |valor: T| {
            lectura
                .iter()
                .find(|(v, _)| *v == valor)
                .map(|(_, texto)| texto.clone())
                .unwrap_or_else(|| "Sin selección".into())
        };

        let inicial = etiqueta(leer(&self.inicial));
        let origen = self.borrador.clone();
        let destino = self.borrador.clone();
        let campo = SettingField::scrollable_dropdown(
            etiquetas.iter().map(|s| (s.clone(), s.clone())).collect(),
            move |cx| etiqueta(leer(origen.read(cx))),
            move |clave, cx| {
                if let Some((valor, _)) = opciones.iter().find(|(_, texto)| *texto == clave) {
                    destino.update(cx, |p, cx| {
                        escribir(p, valor.clone());
                        cx.notify();
                    });
                }
            },
        )
        .default_value(inicial);

        SettingItem::new(titulo, campo).keywords(etiquetas)
    }

    pub fn interruptor(
        &self,
        titulo: &'static str,
        leer: fn(&Preferencias) -> bool,
        escribir: fn(&mut Preferencias, bool),
    ) -> SettingItem {
        let origen = self.borrador.clone();
        let destino = self.borrador.clone();
        SettingItem::new(
            titulo,
            SettingField::switch(
                move |cx| leer(origen.read(cx)),
                move |valor, cx| {
                    destino.update(cx, |p, cx| {
                        escribir(p, valor);
                        cx.notify();
                    });
                },
            )
            .default_value(leer(&self.inicial)),
        )
    }
}

pub(super) fn abrir_carpeta(titulo: &'static str, ruta: PathBuf) -> SettingItem {
    SettingItem::new(
        titulo,
        SettingField::render(move |_, _, _| {
            let ruta = ruta.clone();
            Button::new("abrir-carpeta")
                .outline()
                .small()
                .icon(IconName::FolderOpen)
                .label("Abrir carpeta")
                .on_click(move |_, _, cx| cx.open_with_system(&ruta))
        }),
    )
}
