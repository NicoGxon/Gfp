use gfp_config::{FormatoFecha, FormatoNumero, VistaInicial};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::*;

use super::campos::{Campos, grupo};

pub(super) fn pagina(campos: &Campos, monedas: &[String]) -> SettingPage {
    let inicio = grupo(
        "Inicio",
        &["General"],
        [
            campos
                .selector(
                    "Vista inicial",
                    VistaInicial::TODAS.map(|s| (s, s.etiqueta())),
                    |p| p.formato.vista_inicial,
                    |p, v| p.formato.vista_inicial = v,
                )
                .description("Sección que se muestra al abrir la aplicación."),
            campos.interruptor(
                "Iniciar con la barra lateral colapsada",
                |p| p.apariencia.sidebar_colapsada_inicio,
                |p, v| p.apariencia.sidebar_colapsada_inicio = v,
            ),
        ],
    );

    let formato = grupo(
        "Formato",
        &["General"],
        [
            campos.selector(
                "Formato de fecha",
                FormatoFecha::TODOS.map(|f| (f, f.etiqueta())),
                |p| p.formato.formato_fecha,
                |p, v| p.formato.formato_fecha = v,
            ),
            campos
                .selector(
                    "Formato numérico",
                    FormatoNumero::TODOS.map(|n| (n, n.etiqueta())),
                    |p| p.formato.formato_numero,
                    |p, v| p.formato.formato_numero = v,
                )
                .description("Separadores de miles y decimales en los importes."),
            moneda_predeterminada(campos, monedas),
        ],
    );

    SettingPage::new("General")
        .icon(IconName::SlidersHorizontal)
        .groups([inicio, formato])
}

fn moneda_predeterminada(campos: &Campos, monedas: &[String]) -> SettingItem {
    let titulo = "Moneda predeterminada";
    if monedas.is_empty() {
        return SettingItem::new(
            titulo,
            SettingField::render(|_, _, cx| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Sin monedas")
            }),
        )
        .description("Añade una moneda en Catálogos para poder elegirla.");
    }

    campos.selector(
        titulo,
        monedas
            .iter()
            .map(|codigo| (Some(codigo.clone()), codigo.clone())),
        |p| p.formato.moneda_predeterminada.clone(),
        |p, v| p.formato.moneda_predeterminada = v,
    )
}
