use gfp_config::{
    DiasRetencion, DirectorioApp, FormatoFecha, FormatoNumero, NivelLog, VistaInicial,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::components::escala::{altura_maxima_menu, rem_seguro};
use crate::store::{AppStore, AppStoreEvent};

use super::campos::{Campos, abrir_carpeta, grupo};
use super::sesion::SesionConfiguracion;

pub(super) fn pagina(
    campos: &Campos,
    directorio: &DirectorioApp,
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

    let registro = grupo(
        "Registro y diagnóstico",
        &["General", "registro", "logs", "diagnostico", "trazas"],
        [
            campos
                .selector(
                    "Nivel de registro",
                    NivelLog::TODOS.map(|n| (n, n.etiqueta())),
                    |p| p.registro.nivel,
                    |p, v| p.registro.nivel = v,
                )
                .description("Detalle de eventos registrados. Se aplica de inmediato al guardar."),
            campos
                .interruptor(
                    "Guardar registros en archivo",
                    |p| p.registro.archivo_habilitado,
                    |p, v| p.registro.archivo_habilitado = v,
                )
                .description(
                    "Genera archivos diarios en la carpeta de registros. Se aplica al reiniciar.",
                ),
            campos
                .selector(
                    "Retención de registros",
                    opciones_retencion(campos.inicial.registro.dias_retencion),
                    |p| p.registro.dias_retencion,
                    |p, v| p.registro.dias_retencion = v,
                )
                .description(
                    "Tiempo máximo de conservación de archivos antiguos. Se aplica al reiniciar.",
                ),
            abrir_carpeta("Carpeta de registros", directorio.carpeta_logs())
                .description("Ubicación de los archivos de registro diarios."),
        ],
    );

    SettingPage::new("General")
        .icon(IconName::SlidersHorizontal)
        .groups([inicio, formato, registro])
}

fn opciones_retencion(actual: DiasRetencion) -> Vec<(DiasRetencion, String)> {
    const PREDEFINIDOS: [u16; 5] = [7, 14, 30, 90, 365];
    let mut dias: Vec<u16> = PREDEFINIDOS.to_vec();
    if !dias.contains(&actual.valor()) {
        dias.push(actual.valor());
        dias.sort_unstable();
    }
    dias.into_iter()
        .map(|d| {
            let etiqueta = if d == 1 {
                "1 día".to_owned()
            } else {
                format!("{d} días")
            };
            (DiasRetencion::nuevo(d), etiqueta)
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::opciones_retencion;
    use gfp_config::DiasRetencion;

    #[test]
    fn opciones_retencion_conserva_valores_personalizados_en_orden() {
        let base = opciones_retencion(DiasRetencion::nuevo(14));
        assert_eq!(base.len(), 5);
        assert_eq!(base[1], (DiasRetencion::nuevo(14), "14 días".to_owned()));

        let personalizado = opciones_retencion(DiasRetencion::nuevo(1));
        assert_eq!(personalizado.len(), 6);
        assert_eq!(
            personalizado[0],
            (DiasRetencion::nuevo(1), "1 día".to_owned())
        );

        let intermedio = opciones_retencion(DiasRetencion::nuevo(21));
        assert_eq!(intermedio.len(), 6);
        assert_eq!(
            intermedio[2],
            (DiasRetencion::nuevo(21), "21 días".to_owned())
        );
    }
}
