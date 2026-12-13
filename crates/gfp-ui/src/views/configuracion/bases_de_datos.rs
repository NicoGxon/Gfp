use std::path::Path;

use gfp_config::DirectorioApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, h_flex};
use gpui_kit::*;

use super::campos::abrir_carpeta;

pub(super) fn pagina(
    directorio: &DirectorioApp,
    activa: String,
    window: &mut Window,
    cx: &mut App,
) -> SettingPage {
    let archivos = disponibles(directorio, Path::new(&activa));
    let ruta = SharedString::from(activa);
    let actual = SettingItem::new(
        "Base de datos activa",
        SettingField::render(move |_, _, _| {
            h_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(ruta.clone()),
                )
                .child(Clipboard::new("cfg-copiar-ruta").value(ruta.clone()))
        }),
    )
    .layout(Axis::Vertical)
    .keywords([
        "bases de datos",
        "almacenamiento",
        "sqlite",
        "ruta",
        "ubicación",
    ]);

    let ubicacion = SettingGroup::new()
        .title("Almacenamiento")
        .item(actual)
        .item(abrir_carpeta(
            "Carpeta de bases de datos",
            directorio.carpeta_databases(),
        ));

    let nombre = cx.new(|cx| InputState::new(window, cx).placeholder("Ej.: personal o negocio"));
    let crear = SettingItem::new(
        "Nueva base de datos",
        SettingField::render(move |_, _, _| {
            h_flex()
                .w_full()
                .gap_2()
                .child(div().flex_1().min_w_0().child(Input::new(&nombre)))
                .child(
                    Button::new("cfg-crear-db")
                        .primary()
                        .icon(IconName::Plus)
                        .label("Crear")
                        .disabled(true),
                )
        }),
    )
    .description("La creación de bases de datos aún no está disponible.")
    .layout(Axis::Vertical)
    .keywords(["crear", "sqlite", "administración"]);

    SettingPage::new("Bases de datos")
        .icon(IconName::Database)
        .groups([ubicacion, archivos.item(crear)])
}

fn disponibles(directorio: &DirectorioApp, activa: &Path) -> SettingGroup {
    let grupo = SettingGroup::new().title("Administración");
    let archivos = match directorio.listar_databases() {
        Ok(archivos) => archivos,
        Err(err) => {
            return grupo.item(aviso(format!(
                "No se pudieron listar las bases de datos: {err}"
            )));
        }
    };

    let mut otras = archivos
        .into_iter()
        .filter(|ruta| ruta != activa)
        .peekable();
    if otras.peek().is_none() {
        return grupo.item(aviso("No hay otras bases de datos en la carpeta.".into()));
    }

    grupo
        .description("El cambio y la eliminación de bases de datos aún no están disponibles.")
        .items(otras.map(|ruta| {
            let nombre = ruta
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            SettingItem::new(
                nombre,
                SettingField::render(|_, _, _| {
                    Button::new("cfg-eliminar-db")
                        .ghost()
                        .small()
                        .icon(IconName::Trash)
                        .label("Eliminar")
                        .disabled(true)
                }),
            )
            .keywords(["bases de datos", "sqlite", "eliminar"])
        }))
}

fn aviso(mensaje: String) -> SettingItem {
    SettingItem::render(move |_, _, cx| {
        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(mensaje.clone())
    })
    .keywords(["bases de datos", "sqlite", "disponibles"])
}
