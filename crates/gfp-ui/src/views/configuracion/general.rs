use gfp_config::{FormatoFecha, FormatoNumero, VistaInicial};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::components::escala::{altura_maxima_menu, rem_seguro};
use crate::store::{AppStore, AppStoreEvent};

use super::campos::{Campos, grupo};
use super::sesion::SesionConfiguracion;

pub(super) fn pagina(
    campos: &Campos,
    store: Entity<AppStore>,
    cx: &mut App,
) -> SettingPage {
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
            moneda_predeterminada(store, campos.sesion.clone(), cx),
        ],
    );

    SettingPage::new("General")
        .icon(IconName::SlidersHorizontal)
        .groups([inicio, formato])
}

struct SelectorMoneda {
    store: Entity<AppStore>,
    sesion: Entity<SesionConfiguracion>,
    _subscriptions: [Subscription; 2],
}

impl SelectorMoneda {
    fn new(
        store: Entity<AppStore>,
        sesion: Entity<SesionConfiguracion>,
        cx: &mut Context<Self>,
    ) -> Self {
        let sub_store = cx.subscribe(&store, |_, _, _: &AppStoreEvent, cx| cx.notify());
        let sub_sesion = cx.observe(&sesion, |_, _, cx| cx.notify());
        Self {
            store,
            sesion,
            _subscriptions: [sub_store, sub_sesion],
        }
    }
}

impl Render for SelectorMoneda {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let monedas: Vec<String> = self
            .store
            .read(cx)
            .monedas()
            .iter()
            .map(|m| m.codigo.clone())
            .collect();

        if monedas.is_empty() {
            return div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Sin monedas")
                .into_any_element();
        }

        let actual = self
            .sesion
            .read(cx)
            .borrador()
            .formato
            .moneda_predeterminada
            .clone()
            .filter(|c| monedas.contains(c))
            .or_else(|| monedas.first().cloned())
            .unwrap_or_else(|| "Sin selección".into());
        let sesion = self.sesion.clone();

        Button::new("cfg-moneda-predeterminada")
            .outline()
            .small()
            .min_w(rems(7.5))
            .label(actual.clone())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, window, _| {
                let rem = rem_seguro(window.rem_size());
                menu = menu
                    .min_w(rems(7.5).to_pixels(rem))
                    .max_h(altura_maxima_menu(window, rems(14.)))
                    .scrollable(true);
                for codigo in &monedas {
                    let seleccionado = *codigo == actual;
                    let valor = codigo.clone();
                    let sesion = sesion.clone();
                    menu = menu.item(
                        PopupMenuItem::new(codigo.clone())
                            .checked(seleccionado)
                            .on_click(move |_, _, cx| {
                                sesion.update(cx, |s, cx| {
                                    s.actualizar(
                                        |cfg| cfg.formato.moneda_predeterminada = Some(valor.clone()),
                                        cx,
                                    );
                                });
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }
}

fn moneda_predeterminada(
    store: Entity<AppStore>,
    sesion: Entity<SesionConfiguracion>,
    cx: &mut App,
) -> SettingItem {
    let selector = cx.new(|cx| SelectorMoneda::new(store, sesion, cx));
    SettingItem::new(
        "Moneda predeterminada",
        SettingField::render(move |_, _, _| selector.clone()),
    )
    .description("Se preselecciona al crear cuentas. Depende de las monedas de la base activa.")
    .keywords(["moneda", "divisa", "cuenta", "predeterminada"])
}
