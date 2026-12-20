use gfp_config::{DirectorioApp, EstiloBordes, TamanoFuente};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState, NumberInput};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::apariencia::{CatalogoApariencia, TemaDisponible};
use crate::store::{AppStore, AppStoreEvent};

use super::campos::{Campos, abrir_carpeta, grupo};
use super::sesion::aplicar_preferencia_en_ventana;

fn agrupar_temas(temas: &[TemaDisponible]) -> Vec<(&'static str, Vec<(String, String)>)> {
    let mut oscuros = Vec::new();
    let mut claros = Vec::new();
    let mut personalizados = Vec::new();

    for tema in temas {
        if tema.es_usuario {
            personalizados.push((tema.nombre.clone(), format!("{} (usuario)", tema.nombre)));
        } else if tema.es_oscuro() {
            oscuros.push((tema.nombre.clone(), tema.nombre.clone()));
        } else {
            claros.push((tema.nombre.clone(), tema.nombre.clone()));
        }
    }

    [
        ("Oscuros", oscuros),
        ("Claros", claros),
        ("Personalizados", personalizados),
    ]
    .into_iter()
    .filter(|(_, opciones)| !opciones.is_empty())
    .collect()
}

pub(super) fn pagina(
    campos: &Campos,
    directorio: &DirectorioApp,
    window: &mut Window,
    cx: &mut App,
) -> SettingPage {
    let (grupos_temas, fuentes_ui, fuentes_mono) = {
        let catalogo = cx.global::<CatalogoApariencia>();
        (
            agrupar_temas(&catalogo.temas),
            catalogo.fuentes_ui.clone(),
            catalogo.fuentes_mono.clone(),
        )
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
                .selector_agrupado(
                    "Tema de color",
                    grupos_temas,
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
                .selector_con_palabras(
                    "Fuente de la interfaz",
                    opciones_fuente(&fuentes_ui),
                    &["fuente", "interfaz", "texto", "sistema"],
                    |p| p.apariencia.fuente_ui.clone(),
                    |p, v| p.apariencia.fuente_ui = v,
                )
                .description(
                    "Familias proporcionales del sistema para menús, botones y formularios.",
                ),
            campos
                .selector_con_palabras(
                    "Fuente monoespaciada",
                    opciones_fuente(&fuentes_mono),
                    &["fuente", "monoespaciada", "importes", "sistema"],
                    |p| p.apariencia.fuente_mono.clone(),
                    |p, v| p.apariencia.fuente_mono = v,
                )
                .description(
                    "Familias monoespaciadas del sistema para alinear las columnas de importes.",
                ),
            campo_tamano_fuente(campos, window, cx),
        ],
    );

    SettingPage::new("Apariencia")
        .icon(IconName::Palette)
        .default_open(true)
        .groups([interfaz, tipografia])
}

fn campo_tamano_fuente(campos: &Campos, window: &mut Window, cx: &mut App) -> SettingItem {
    let inicial = campos.inicial.apariencia.tamano_fuente;
    let store_dirty = campos.store.clone();
    let store_reset = campos.store.clone();
    let control = cx.new(|cx| ControlTamanoFuente::new(campos.store.clone(), window, cx));

    let control_confirmar = control.downgrade();
    campos.al_confirmar(move |window, cx| {
        let _ = control_confirmar.update(cx, |this, cx| this.confirmar_entrada(window, cx));
    });

    SettingItem::new(
        "Tamaño de fuente",
        SettingField::render(move |_, _, _| control.clone()).on_reset(
            move |cx| store_dirty.read(cx).configuracion().apariencia.tamano_fuente != inicial,
            move |window, cx| {
                aplicar_preferencia_en_ventana(
                    &store_reset,
                    |cfg| cfg.apariencia.tamano_fuente = inicial,
                    window,
                    cx,
                );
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
    store: Entity<AppStore>,
    input: Entity<InputState>,
    ultimo_valor: TamanoFuente,
    _subscriptions: [Subscription; 2],
}

impl ControlTamanoFuente {
    fn new(
        store: Entity<AppStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let actual = store.read(cx).configuracion().apariencia.tamano_fuente;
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
                InputEvent::Change => this.aplicar_si_valido(window, cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.confirmar_entrada(window, cx);
                }
                _ => {}
            },
        );
        let sub_store = cx.subscribe(&store, |_, _, _: &AppStoreEvent, cx| cx.notify());

        Self {
            store,
            input,
            ultimo_valor: actual,
            _subscriptions: [sub_input, sub_store],
        }
    }

    fn aplicar(
        &mut self,
        nuevo: TamanoFuente,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let actual = self.store.read(cx).configuracion().apariencia.tamano_fuente;
        if actual == nuevo {
            self.ultimo_valor = actual;
            return true;
        }
        if aplicar_preferencia_en_ventana(
            &self.store,
            |cfg| cfg.apariencia.tamano_fuente = nuevo,
            window,
            cx,
        ) {
            self.ultimo_valor = nuevo;
            true
        } else {
            self.ultimo_valor = actual;
            false
        }
    }

    fn aplicar_si_valido(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.input.read(cx).value();
        if let Some(nuevo) = TamanoFuente::desde_texto_en_vivo(&texto)
            && !self.aplicar(nuevo, window, cx)
        {
            let restaurado = self.ultimo_valor.valor().to_string();
            self.input
                .update(cx, |input, cx| input.set_value(restaurado, window, cx));
        }
    }

    fn confirmar_entrada(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.input.read(cx).value().to_string();
        let actual = self.store.read(cx).configuracion().apariencia.tamano_fuente;
        let resuelto = TamanoFuente::desde_texto(&texto).unwrap_or(actual);

        self.aplicar(resuelto, window, cx);
        let persistido = self.store.read(cx).configuracion().apariencia.tamano_fuente;
        let normalizado = persistido.valor().to_string();
        if texto != normalizado {
            self.input
                .update(cx, |input, cx| input.set_value(normalizado, window, cx));
        }
    }
}

impl Render for ControlTamanoFuente {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actual = self.store.read(cx).configuracion().apariencia.tamano_fuente;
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

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::component::theme::{ThemeConfig, ThemeMode};

    use super::agrupar_temas;
    use crate::apariencia::TemaDisponible;

    fn tema_prueba(nombre: &str, mode: ThemeMode, es_usuario: bool) -> TemaDisponible {
        let mut config = ThemeConfig::default();
        config.name = nombre.to_string().into();
        config.mode = mode;
        TemaDisponible {
            nombre: nombre.to_string(),
            es_usuario,
            config: Rc::new(config),
        }
    }

    #[test]
    fn agrupa_temas_por_modo_y_personalizados() {
        let temas = vec![
            tema_prueba("Light", ThemeMode::Light, false),
            tema_prueba("Dark", ThemeMode::Dark, false),
            tema_prueba("Catppuccin Mocha", ThemeMode::Dark, false),
            tema_prueba("Catppuccin Latte", ThemeMode::Light, false),
        ];

        let grupos = agrupar_temas(&temas);
        assert_eq!(grupos.len(), 2);
        assert_eq!(grupos[0].0, "Oscuros");
        assert_eq!(
            grupos[0].1,
            vec![
                ("Dark".into(), "Dark".into()),
                ("Catppuccin Mocha".into(), "Catppuccin Mocha".into()),
            ]
        );
        assert_eq!(grupos[1].0, "Claros");
        assert_eq!(
            grupos[1].1,
            vec![
                ("Light".into(), "Light".into()),
                ("Catppuccin Latte".into(), "Catppuccin Latte".into()),
            ]
        );

        let mut con_usuario = temas;
        con_usuario.push(tema_prueba("Mi Tema", ThemeMode::Dark, true));
        let grupos = agrupar_temas(&con_usuario);
        assert_eq!(grupos.len(), 3);
        assert_eq!(grupos[2].0, "Personalizados");
        assert_eq!(
            grupos[2].1,
            vec![("Mi Tema".into(), "Mi Tema (usuario)".into())]
        );
    }
}
