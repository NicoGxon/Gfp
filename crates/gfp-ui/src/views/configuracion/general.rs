use gfp_config::{
    DiasRetencion, DirectorioApp, FormatoFecha, FormatoNumero, NivelLog, VistaInicial,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::*;

use crate::actualizador::{ActualizadorApp, EstadoActualizacion};
use crate::components::ButtonEtiquetaExt;
use crate::components::escala::{altura_maxima_menu, rem_seguro};
use crate::store::{AppStore, AppStoreEvent};

use super::campos::{Campos, abrir_carpeta, grupo};
use super::sesion::aplicar_preferencia_en_ventana;

pub(super) fn pagina(
    campos: &Campos,
    directorio: &DirectorioApp,
    actualizador: Entity<ActualizadorApp>,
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
            campos
                .interruptor(
                    "Iniciar con la barra lateral colapsada",
                    |p| p.apariencia.sidebar_colapsada_inicio,
                    |p, v| p.apariencia.sidebar_colapsada_inicio = v,
                )
                .description("Se aplica al volver a abrir GFP."),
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
            moneda_predeterminada(campos.store.clone(), cx),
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
                .description("Detalle de eventos registrados. Se aplica de inmediato."),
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

    let actualizaciones = grupo(
        "Actualizaciones",
        &["General", "actualizacion", "version", "descargar", "reiniciar"],
        [
            campos
                .interruptor(
                    "Buscar actualizaciones al iniciar",
                    |p| p.actualizaciones.buscar_al_inicio,
                    |p, v| p.actualizaciones.buscar_al_inicio = v,
                )
                .description(
                    "Consulta en segundo plano si existe una nueva versión oficial de GFP.",
                ),
            control_actualizaciones(actualizador, cx),
        ],
    );

    SettingPage::new("General")
        .icon(IconName::SlidersHorizontal)
        .groups([inicio, formato, actualizaciones, registro])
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
    _subscription: Subscription,
}

impl SelectorMoneda {
    fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_, _, _: &AppStoreEvent, cx| cx.notify());
        Self {
            store,
            _subscription: subscription,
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
            .store
            .read(cx)
            .configuracion()
            .formato
            .moneda_predeterminada
            .clone()
            .filter(|c| monedas.contains(c))
            .or_else(|| monedas.first().cloned())
            .unwrap_or_else(|| "Sin selección".into());
        let store = self.store.clone();

        Button::new("cfg-moneda-predeterminada")
            .outline()
            .small()
            .min_w(rems(7.5))
            .etiqueta(actual.clone())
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
                    let store = store.clone();
                    menu = menu.item(
                        PopupMenuItem::new(codigo.clone())
                            .checked(seleccionado)
                            .on_click(move |_, window, cx| {
                                aplicar_preferencia_en_ventana(
                                    &store,
                                    |cfg| cfg.formato.moneda_predeterminada = Some(valor.clone()),
                                    window,
                                    cx,
                                );
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }
}

fn moneda_predeterminada(store: Entity<AppStore>, cx: &mut App) -> SettingItem {
    let selector = cx.new(|cx| SelectorMoneda::new(store, cx));
    SettingItem::new(
        "Moneda predeterminada",
        SettingField::render(move |_, _, _| selector.clone()),
    )
    .description("Se preselecciona al crear cuentas. Depende de las monedas de la base activa.")
    .keywords(["moneda", "divisa", "cuenta", "predeterminada"])
}

struct ControlActualizaciones {
    actualizador: Entity<ActualizadorApp>,
    _subscription: Subscription,
}

impl ControlActualizaciones {
    fn new(actualizador: Entity<ActualizadorApp>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&actualizador, |_, _, cx| cx.notify());
        Self {
            actualizador,
            _subscription: subscription,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AccionActualizacion {
    Buscar,
    Aplicar,
}

#[derive(Debug, PartialEq, Eq)]
struct DescriptorActualizacion {
    id_boton: &'static str,
    etiqueta_boton: String,
    icono: IconName,
    primario: bool,
    deshabilitado: bool,
    accion: AccionActualizacion,
}

fn describir_estado_actualizacion(estado: &EstadoActualizacion) -> DescriptorActualizacion {
    match estado {
        EstadoActualizacion::Inactivo | EstadoActualizacion::AlDia => DescriptorActualizacion {
            id_boton: "cfg-buscar-actualizacion",
            etiqueta_boton: "Buscar ahora".to_owned(),
            icono: IconName::RefreshCw,
            primario: false,
            deshabilitado: false,
            accion: AccionActualizacion::Buscar,
        },
        EstadoActualizacion::Comprobando => DescriptorActualizacion {
            id_boton: "cfg-buscar-actualizacion",
            etiqueta_boton: "Buscando...".to_owned(),
            icono: IconName::RefreshCw,
            primario: false,
            deshabilitado: true,
            accion: AccionActualizacion::Buscar,
        },
        EstadoActualizacion::Disponible(info) => DescriptorActualizacion {
            id_boton: "cfg-aplicar-actualizacion",
            etiqueta_boton: format!("Actualizar a {}", info.tag),
            icono: IconName::Download,
            primario: true,
            deshabilitado: false,
            accion: AccionActualizacion::Aplicar,
        },
        EstadoActualizacion::Actualizando(_) => DescriptorActualizacion {
            id_boton: "cfg-aplicar-actualizacion",
            etiqueta_boton: "Actualizando...".to_owned(),
            icono: IconName::RefreshCw,
            primario: true,
            deshabilitado: true,
            accion: AccionActualizacion::Aplicar,
        },
    }
}

impl Render for ControlActualizaciones {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vista = describir_estado_actualizacion(self.actualizador.read(cx).estado());
        let actualizador = self.actualizador.clone();
        let accion = vista.accion;

        let base = Button::new(vista.id_boton)
            .small()
            .disabled(vista.deshabilitado)
            .icon(vista.icono)
            .etiqueta(vista.etiqueta_boton);

        let estilizado = if vista.primario {
            base.primary()
        } else {
            base.outline()
        };

        if vista.deshabilitado {
            estilizado
        } else {
            estilizado.on_click(move |_, window, cx| match accion {
                AccionActualizacion::Buscar => {
                    actualizador.update(cx, |a, cx| a.buscar_ahora(window, cx));
                }
                AccionActualizacion::Aplicar => {
                    actualizador.update(cx, |a, cx| a.aplicar_y_reiniciar(window, cx));
                }
            })
        }
    }
}

fn control_actualizaciones(actualizador: Entity<ActualizadorApp>, cx: &mut App) -> SettingItem {
    let control = cx.new(|cx| ControlActualizaciones::new(actualizador, cx));
    SettingItem::new(
        "Comprobar ahora",
        SettingField::render(move |_, _, _| control.clone()),
    )
    .description("Busca una nueva versión en GitHub Releases y permite actualizar y reiniciar.")
    .keywords(["actualizar", "buscar", "version", "release", "reiniciar"])
}

#[cfg(test)]
mod tests {
    use super::{AccionActualizacion, describir_estado_actualizacion, opciones_retencion};
    use crate::actualizador::EstadoActualizacion;
    use gfp_config::DiasRetencion;
    use gfp_updater::ActualizacionDisponible;

    #[test]
    fn descriptor_actualizacion_mapea_estados_y_acciones_correctamente() {
        let info = ActualizacionDisponible {
            version: "0.2.0".into(),
            tag: "v0.2.0".into(),
            url_descarga: "https://github.com/NicoGxon/Gfp/releases/download/v0.2.0/gfp.tar.gz"
                .into(),
            sha256: "a".repeat(64),
            tamano_bytes: Some(1024),
            url_notas: None,
        };

        let inactivo = describir_estado_actualizacion(&EstadoActualizacion::Inactivo);
        assert_eq!(inactivo.etiqueta_boton, "Buscar ahora");
        assert!(!inactivo.deshabilitado && !inactivo.primario);
        assert_eq!(inactivo.accion, AccionActualizacion::Buscar);

        let comprobando = describir_estado_actualizacion(&EstadoActualizacion::Comprobando);
        assert!(comprobando.deshabilitado && !comprobando.primario);

        let al_dia = describir_estado_actualizacion(&EstadoActualizacion::AlDia);
        assert_eq!(al_dia.etiqueta_boton, "Buscar ahora");
        assert!(!al_dia.deshabilitado);

        let disponible =
            describir_estado_actualizacion(&EstadoActualizacion::Disponible(info.clone()));
        assert_eq!(disponible.etiqueta_boton, "Actualizar a v0.2.0");
        assert!(disponible.primario && !disponible.deshabilitado);
        assert_eq!(disponible.accion, AccionActualizacion::Aplicar);

        let actualizando = describir_estado_actualizacion(&EstadoActualizacion::Actualizando(info));
        assert!(actualizando.primario && actualizando.deshabilitado);
    }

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
