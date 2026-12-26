use gfp_config::{DirectorioApp, EfectoFondo, EstiloBordes, OpacidadVentana, TamanoFuente};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState, NumberInput};
use gpui_kit::component::setting::{SettingField, SettingItem, SettingPage};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::*;

use crate::apariencia::{CatalogoApariencia, TemaDisponible, aplicar_apariencia_en_ventana};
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

    let control_opacidad = cx.new(|cx| ControlOpacidad::new(campos.store.clone(), window, cx));
    let store_aviso = campos.store.clone();
    let control_opacidad_aviso = control_opacidad.clone();
    let transparencia = grupo(
        "Transparencia",
        &["Apariencia", "transparencia", "ventana", "cristal"],
        [
            campo_opacidad(campos, control_opacidad),
            campos
                .selector_con_palabras(
                    "Efecto de fondo",
                    EfectoFondo::TODOS.map(|e| (e, e.etiqueta())),
                    &[
                        "blur",
                        "desenfoque",
                        "efecto",
                        "fondo",
                        "cristal",
                        "transparencia",
                    ],
                    |p| p.apariencia.efecto_fondo,
                    |p, v| p.apariencia.efecto_fondo = v,
                )
                .description(
                    "Difumina el contenido detrás de la ventana cuando la opacidad es menor al 100%. Requiere soporte del compositor.",
                ),
        ],
    )
    .footer(move |_, cx| {
        let efecto = store_aviso.read(cx).configuracion().apariencia.efecto_fondo;
        let opacidad = control_opacidad_aviso.read(cx).valor_visible();
        if efecto == EfectoFondo::Desenfoque && opacidad.es_opaca() {
            h_flex()
                .debug_selector(|| "cfg-aviso-desenfoque-opaco".into())
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(cx.theme().warning)
                .child(Icon::new(IconName::Info).size(px(14.)).flex_shrink_0())
                .child(
                    "El desenfoque de fondo solo es visible cuando la opacidad es menor al 100%.",
                )
                .into_any_element()
        } else {
            Empty.into_any_element()
        }
    });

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
        .groups([interfaz, transparencia, tipografia])
}

fn campo_opacidad(campos: &Campos, control: Entity<ControlOpacidad>) -> SettingItem {
    let inicial = campos.inicial.apariencia.opacidad;
    let store_dirty = campos.store.clone();
    let store_reset = campos.store.clone();

    let control_confirmar = control.downgrade();
    campos.al_confirmar(move |window, cx| {
        let _ = control_confirmar.update(cx, |this, cx| this.confirmar_pendiente(window, cx));
    });

    SettingItem::new(
        "Opacidad de la ventana",
        SettingField::render(move |_, _, _| control.clone()).on_reset(
            move |cx| store_dirty.read(cx).configuracion().apariencia.opacidad != inicial,
            move |window, cx| {
                aplicar_preferencia_en_ventana(
                    &store_reset,
                    |cfg| cfg.apariencia.opacidad = inicial,
                    window,
                    cx,
                );
            },
        ),
    )
    .description(format!(
        "Transparencia del fondo de la ventana ({}% a {}%). Al {}% la ventana es sólida.",
        OpacidadVentana::MIN,
        OpacidadVentana::MAX,
        OpacidadVentana::MAX
    ))
    .keywords([
        "opacidad",
        "transparencia",
        "alfa",
        "ventana",
        "fondo",
        "cristal",
    ])
}

struct ControlOpacidad {
    store: Entity<AppStore>,
    slider: Entity<SliderState>,
    valor_visible: OpacidadVentana,
    ultimo_guardado: OpacidadVentana,
    _subscriptions: [Subscription; 2],
}

impl ControlOpacidad {
    fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let actual = store.read(cx).configuracion().apariencia.opacidad;
        let slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(OpacidadVentana::MIN))
                .max(f32::from(OpacidadVentana::MAX))
                .step(1.0)
                .default_value(f32::from(actual.valor()))
        });

        let sub_slider = cx.subscribe_in(
            &slider,
            window,
            |this, _, event: &SliderEvent, window, cx| match event {
                SliderEvent::Change(valor) => {
                    if let Some(opacidad) = OpacidadVentana::desde_f64(f64::from(valor.start())) {
                        this.previsualizar(opacidad, window, cx);
                    }
                }
                SliderEvent::Release(valor) => {
                    let opacidad = OpacidadVentana::desde_f64(f64::from(valor.start()))
                        .unwrap_or(this.valor_visible);
                    this.persistir(opacidad, window, cx);
                }
            },
        );
        let sub_store = cx.subscribe(&store, |_, _, _: &AppStoreEvent, cx| cx.notify());

        Self {
            store,
            slider,
            valor_visible: actual,
            ultimo_guardado: actual,
            _subscriptions: [sub_slider, sub_store],
        }
    }

    fn valor_visible(&self) -> OpacidadVentana {
        self.valor_visible
    }

    fn previsualizar(
        &mut self,
        opacidad: OpacidadVentana,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.valor_visible == opacidad {
            return;
        }
        self.valor_visible = opacidad;
        let mut vista_previa = self.store.read(cx).configuracion().apariencia.clone();
        vista_previa.opacidad = opacidad;
        aplicar_apariencia_en_ventana(&vista_previa, Some(window), cx);
        cx.notify();
    }

    fn persistir(
        &mut self,
        opacidad: OpacidadVentana,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.valor_visible = opacidad;
        let actual = self.store.read(cx).configuracion().apariencia.opacidad;
        if actual == opacidad {
            self.ultimo_guardado = actual;
            return;
        }
        if aplicar_preferencia_en_ventana(
            &self.store,
            |cfg| cfg.apariencia.opacidad = opacidad,
            window,
            cx,
        ) {
            self.ultimo_guardado = opacidad;
        } else {
            let persistida = self.store.read(cx).configuracion().apariencia.clone();
            self.ultimo_guardado = persistida.opacidad;
            self.valor_visible = persistida.opacidad;
            aplicar_apariencia_en_ventana(&persistida, Some(window), cx);
            self.slider.update(cx, |slider, cx| {
                slider.set_value(f32::from(persistida.opacidad.valor()), window, cx);
            });
        }
        cx.notify();
    }

    fn confirmar_pendiente(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self.store.read(cx).configuracion().apariencia.opacidad;
        if self.valor_visible != actual {
            self.persistir(self.valor_visible, window, cx);
        }
    }
}

impl Render for ControlOpacidad {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actual = self.store.read(cx).configuracion().apariencia.opacidad;
        if actual != self.ultimo_guardado {
            self.ultimo_guardado = actual;
            self.valor_visible = actual;
            self.slider.update(cx, |slider, cx| {
                slider.set_value(f32::from(actual.valor()), window, cx);
            });
        }

        let theme = cx.theme();
        h_flex()
            .debug_selector(|| "cfg-opacidad-control".into())
            .w(rems(13.5))
            .items_center()
            .gap_3()
            .child(
                div().flex_1().min_w_0().child(
                    Slider::new(&self.slider)
                        .accessibility_label("Opacidad de la ventana"),
                ),
            )
            .child(
                div()
                    .debug_selector(|| "cfg-opacidad-valor".into())
                    .w(rems(2.75))
                    .flex_shrink_0()
                    .text_right()
                    .text_xs()
                    .font_family(theme.mono_font_family.clone())
                    .text_color(theme.muted_foreground)
                    .child(format!("{}%", self.valor_visible.valor())),
            )
    }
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
