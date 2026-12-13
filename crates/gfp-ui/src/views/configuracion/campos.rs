use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::setting::{SettingField, SettingItem};
use gpui_kit::*;

use super::preferencias::Preferencias;

type OnChange = Rc<dyn Fn(&Preferencias, &mut App)>;

/// Enlaza los controles al borrador y permite restablecer cada página a
/// los valores que tenía al abrir el diálogo.
pub(super) struct Campos {
    inicial: Preferencias,
    borrador: Entity<Preferencias>,
    on_change: OnChange,
}

impl Campos {
    pub fn new(
        inicial: Preferencias,
        on_change: impl Fn(&Preferencias, &mut App) + 'static,
        cx: &mut App,
    ) -> Self {
        Self {
            borrador: cx.new(|_| inicial.clone()),
            inicial,
            on_change: Rc::new(on_change),
        }
    }

    pub fn borrador(&self) -> Entity<Preferencias> {
        self.borrador.clone()
    }

    pub fn inicial(&self) -> &Preferencias {
        &self.inicial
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
        let on_change = self.on_change.clone();
        let campo = SettingField::scrollable_dropdown(
            etiquetas.iter().map(|s| (s.clone(), s.clone())).collect(),
            move |cx| etiqueta(leer(origen.read(cx))),
            move |clave, cx| {
                if let Some((valor, _)) = opciones.iter().find(|(_, texto)| *texto == clave) {
                    let actualizado = destino.update(cx, |p, cx| {
                        escribir(p, valor.clone());
                        cx.notify();
                        p.clone()
                    });
                    on_change(&actualizado, cx);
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
        let on_change = self.on_change.clone();
        SettingItem::new(
            titulo,
            SettingField::switch(
                move |cx| leer(origen.read(cx)),
                move |valor, cx| {
                    let actualizado = destino.update(cx, |p, cx| {
                        escribir(p, valor);
                        cx.notify();
                        p.clone()
                    });
                    on_change(&actualizado, cx);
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
            Button::new(SharedString::from(format!("abrir-carpeta-{titulo}")))
                .outline()
                .small()
                .icon(IconName::FolderOpen)
                .label("Abrir carpeta")
                .on_click(move |_, _, cx| cx.open_with_system(&ruta))
        }),
    )
}
