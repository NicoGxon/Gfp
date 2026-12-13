use std::path::PathBuf;
use std::rc::Rc;

use gfp_config::Configuracion;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem};
use gpui_kit::component::Sizable;
use gpui_kit::*;

use super::sesion::SesionConfiguracion;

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
        let (valores, menu): (Vec<_>, Vec<_>) = opciones
            .into_iter()
            .enumerate()
            .map(|(i, (valor, etiqueta))| {
                let clave = SharedString::from(i.to_string());
                ((valor, clave.clone()), (clave, etiqueta.into()))
            })
            .unzip();
        let etiquetas: Vec<_> = menu.iter().map(|(_, texto)| texto.clone()).collect();
        let valores = Rc::new(valores);
        let lectura = valores.clone();
        let clave = move |config: &Configuracion| {
            let actual = leer(config);
            lectura
                .iter()
                .find(|(v, _)| *v == actual)
                .map(|(_, id)| id.clone())
                .unwrap_or_else(|| "Sin selección".into())
        };

        let inicial = clave(&self.inicial);
        let sesion = self.sesion.clone();
        let actualizar = self.escritor(escribir);
        let campo = SettingField::scrollable_dropdown(
            menu,
            move |cx| clave(sesion.read(cx).borrador()),
            move |id, cx| {
                if let Some((valor, _)) = valores.iter().find(|(_, clave)| *clave == id) {
                    actualizar(valor.clone(), cx);
                }
            },
        )
        .default_value(inicial);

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
