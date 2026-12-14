use gfp_config::{DirectorioApp, EstiloBordes, TamanoFuente};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState, NumberInput};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::apariencia::CatalogoApariencia;

use super::campos::{Campos, abrir_carpeta, grupo};
use super::sesion::SesionConfiguracion;

pub(super) fn pagina(
    campos: &Campos,
    directorio: &DirectorioApp,
    window: &mut Window,
    cx: &mut App,
) -> SettingPage {
    let (opciones_temas, fuentes_ui, fuentes_mono) = {
        let catalogo = cx.global::<CatalogoApariencia>();
        let temas = catalogo
            .temas
            .iter()
            .map(|t| {
                let etiqueta = if t.es_usuario {
                    format!("{} (usuario)", t.nombre)
                } else {
                    t.nombre.clone()
                };
                (t.nombre.clone(), etiqueta)
            })
            .collect::<Vec<_>>();
        (temas, catalogo.fuentes_ui.clone(), catalogo.fuentes_mono.clone())
    };

    let opciones_fuente = |familias: &[String]| {
        std::iter::once((None, "Sistema".to_owned()))
            .chain(
                familias
                    .iter()
                    .map(|nombre| (Some(nombre.clone()), nombre.clone())),
            )
            .collect::<Vec<_>>()
    };

    let interfaz = grupo(
        "Interfaz",
        &["Apariencia"],
        [
            campos
                .selector(
                    "Tema de color",
                    opciones_temas,
                    |p| p.apariencia.tema.clone(),
                    |p, v| p.apariencia.tema = v,
                )
                .description("Paleta de colores de la aplicación."),
            campos
                .selector(
                    "Estilo de bordes",
                    EstiloBordes::TODOS.map(|b| (b, b.etiqueta())),
                    |p| p.apariencia.estilo_bordes,
                    |p, v| p.apariencia.estilo_bordes = v,
                )
                .description("Forma de las esquinas en botones y paneles."),
            abrir_carpeta("Temas personalizados", directorio.carpeta_themes())
                .description("Carpeta para archivos de tema .json."),
        ],
    );

    let tipografia = grupo(
        "Tipografía",
        &["Apariencia", "tipografia"],
        [
            campos
                .selector(
                    "Fuente de la interfaz",
                    opciones_fuente(&fuentes_ui),
                    |p| p.apariencia.fuente_ui.clone(),
                    |p, v| p.apariencia.fuente_ui = v,
                )
                .description("Fuentes proporcionales para menús, botones y formularios."),
            campos
                .selector(
                    "Fuente monoespaciada",
                    opciones_fuente(&fuentes_mono),
                    |p| p.apariencia.fuente_mono.clone(),
                    |p, v| p.apariencia.fuente_mono = v,
                )
                .description("Mantiene alineadas las columnas de importes."),
            campo_tamano_fuente(campos, window, cx),
            abrir_carpeta("Fuentes personalizadas", directorio.carpeta_fonts())
                .description("Carpeta para archivos de fuente .ttf y .otf."),
        ],
    );

    SettingPage::new("Apariencia")
        .icon(IconName::Palette)
        .default_open(true)
        .groups([interfaz, tipografia])
}

fn campo_tamano_fuente(campos: &Campos, window: &mut Window, cx: &mut App) -> SettingItem {
    let inicial = campos.inicial.apariencia.tamano_fuente;
    let sesion_dirty = campos.sesion.clone();
    let sesion_reset = campos.sesion.clone();
    let control = cx.new(|cx| ControlTamanoFuente::new(campos.sesion.clone(), window, cx));

    SettingItem::new(
        "Tamaño de fuente",
        SettingField::render(move |_, _, _| control.clone()).on_reset(
            move |cx| sesion_dirty.read(cx).borrador().apariencia.tamano_fuente != inicial,
            move |_, cx| {
                sesion_reset.update(cx, |s, cx| {
                    s.actualizar(|cfg| cfg.apariencia.tamano_fuente = inicial, cx);
                });
            },
        ),
    )
    .description(format!(
        "Tamaño base del texto en píxeles ({} a {} px).",
        TamanoFuente::MIN,
        TamanoFuente::MAX
    ))
    .keywords(["tamano", "tamaño", "fuente", "texto", "zoom", "px"])
}

struct ControlTamanoFuente {
    sesion: Entity<SesionConfiguracion>,
    input: Entity<InputState>,
    ultimo_valor: TamanoFuente,
    _subscriptions: [Subscription; 2],
}

impl ControlTamanoFuente {
    fn new(
        sesion: Entity<SesionConfiguracion>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let actual = sesion.read(cx).borrador().apariencia.tamano_fuente;
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(actual.valor().to_string())
                .step(1.0)
                .min(f64::from(TamanoFuente::MIN))
                .max(f64::from(TamanoFuente::MAX))
        });

        let sub_input = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.previsualizar_si_valido(cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.confirmar_entrada(window, cx);
                }
                _ => {}
            },
        );
        let sub_sesion = cx.observe(&sesion, |_, _, cx| cx.notify());

        Self {
            sesion,
            input,
            ultimo_valor: actual,
            _subscriptions: [sub_input, sub_sesion],
        }
    }

    fn aplicar(&mut self, nuevo: TamanoFuente, cx: &mut Context<Self>) {
        if self.ultimo_valor == nuevo {
            return;
        }
        self.ultimo_valor = nuevo;
        self.sesion.update(cx, |s, cx| {
            s.actualizar(|cfg| cfg.apariencia.tamano_fuente = nuevo, cx);
        });
    }

    /// Previsualiza en vivo solo cuando el número escrito ya es definitivo:
    /// evita que escribir el primer dígito de "20" encoja la interfaz a `MIN`.
    fn previsualizar_si_valido(&mut self, cx: &mut Context<Self>) {
        let texto = self.input.read(cx).value();
        let Ok(valor) = texto.trim().parse::<u16>() else {
            return;
        };
        if valor >= TamanoFuente::MIN {
            self.aplicar(TamanoFuente::nuevo(valor), cx);
        }
    }

    fn confirmar_entrada(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.input.read(cx).value().to_string();
        let resuelto = texto
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| {
                let redondeado = v
                    .round()
                    .clamp(f64::from(TamanoFuente::MIN), f64::from(TamanoFuente::MAX));
                TamanoFuente::nuevo(redondeado as u16)
            })
            .unwrap_or_else(|| self.sesion.read(cx).borrador().apariencia.tamano_fuente);

        self.aplicar(resuelto, cx);
        let normalizado = resuelto.valor().to_string();
        if texto != normalizado {
            self.input
                .update(cx, |input, cx| input.set_value(normalizado, window, cx));
        }
    }
}

impl Render for ControlTamanoFuente {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actual = self.sesion.read(cx).borrador().apariencia.tamano_fuente;
        if actual != self.ultimo_valor {
            self.ultimo_valor = actual;
            self.input.update(cx, |input, cx| {
                input.set_value(actual.valor().to_string(), window, cx);
            });
        }

        NumberInput::new(&self.input)
            .small()
            .w(rems(8.5))
            .accessibility_label("Tamaño de fuente")
            .suffix(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("px"),
            )
    }
}
