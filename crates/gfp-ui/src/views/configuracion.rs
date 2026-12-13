use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme, Disableable, Icon, Sizable, StyledExt, WindowExt,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::form::{form_field, toggle_button};
use crate::store::AppStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PestanaConfig {
    Apariencia,
    Formato,
    BasesDeDatos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TemaVisual {
    Light,
    Dark,
    CatppuccinMocha,
    CatppuccinLatte,
    GruvboxDark,
    GruvboxLight,
    Neon,
}

impl TemaVisual {
    const TODOS: [TemaVisual; 7] = [
        TemaVisual::Light,
        TemaVisual::Dark,
        TemaVisual::CatppuccinMocha,
        TemaVisual::CatppuccinLatte,
        TemaVisual::GruvboxDark,
        TemaVisual::GruvboxLight,
        TemaVisual::Neon,
    ];

    fn etiqueta(self) -> &'static str {
        match self {
            TemaVisual::Light => "Light",
            TemaVisual::Dark => "Dark",
            TemaVisual::CatppuccinMocha => "Catppuccin Mocha",
            TemaVisual::CatppuccinLatte => "Catppuccin Latte",
            TemaVisual::GruvboxDark => "Gruvbox Dark",
            TemaVisual::GruvboxLight => "Gruvbox Light",
            TemaVisual::Neon => "Neon",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TamanoFuente {
    Pequeno,
    Normal,
    Grande,
}

impl TamanoFuente {
    const TODOS: [TamanoFuente; 3] = [
        TamanoFuente::Pequeno,
        TamanoFuente::Normal,
        TamanoFuente::Grande,
    ];

    fn etiqueta(self) -> &'static str {
        match self {
            TamanoFuente::Pequeno => "Pequeño (14px)",
            TamanoFuente::Normal => "Normal (16px)",
            TamanoFuente::Grande => "Grande (18px)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EstiloBordes {
    Cuadrado,
    Estandar,
    Redondeado,
}

impl EstiloBordes {
    const TODOS: [EstiloBordes; 3] = [
        EstiloBordes::Cuadrado,
        EstiloBordes::Estandar,
        EstiloBordes::Redondeado,
    ];

    fn etiqueta(self) -> &'static str {
        match self {
            EstiloBordes::Cuadrado => "Cuadrado",
            EstiloBordes::Estandar => "Estándar",
            EstiloBordes::Redondeado => "Redondeado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormatoFecha {
    Iso,
    Latam,
    Usa,
}

impl FormatoFecha {
    const TODOS: [FormatoFecha; 3] = [FormatoFecha::Iso, FormatoFecha::Latam, FormatoFecha::Usa];

    fn etiqueta(self) -> &'static str {
        match self {
            FormatoFecha::Iso => "YYYY-MM-DD",
            FormatoFecha::Latam => "DD/MM/YYYY",
            FormatoFecha::Usa => "MM/DD/YYYY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormatoNumero {
    PuntoDecimal,
    ComaDecimal,
}

impl FormatoNumero {
    const TODOS: [FormatoNumero; 2] = [FormatoNumero::PuntoDecimal, FormatoNumero::ComaDecimal];

    fn etiqueta(self) -> &'static str {
        match self {
            FormatoNumero::PuntoDecimal => "1,234.56",
            FormatoNumero::ComaDecimal => "1.234,56",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VistaInicial {
    Resumen,
    Movimientos,
    Cuentas,
    Catalogos,
}

impl VistaInicial {
    const TODAS: [VistaInicial; 4] = [
        VistaInicial::Resumen,
        VistaInicial::Movimientos,
        VistaInicial::Cuentas,
        VistaInicial::Catalogos,
    ];

    fn etiqueta(self) -> &'static str {
        match self {
            VistaInicial::Resumen => "Resumen",
            VistaInicial::Movimientos => "Movimientos",
            VistaInicial::Cuentas => "Cuentas",
            VistaInicial::Catalogos => "Catálogos",
        }
    }
}

pub struct ConfiguracionModal {
    store: Entity<AppStore>,
    pestana: PestanaConfig,

    // Apariencia (estado solo visual por ahora)
    tema: TemaVisual,
    fuente_ui: SharedString,
    fuente_mono: SharedString,
    tamano_fuente: TamanoFuente,
    estilo_bordes: EstiloBordes,
    sidebar_colapsada_inicio: bool,

    // Formato y general (estado solo visual por ahora)
    formato_fecha: FormatoFecha,
    formato_numero: FormatoNumero,
    moneda_predeterminada: Option<String>,
    vista_inicial: VistaInicial,

    // Bases de datos (estado solo visual por ahora)
    nueva_db_input: Entity<InputState>,
}

impl ConfiguracionModal {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nueva_db_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Ej: personal, negocio, presupuesto-2026")
        });

        let tema_inicial = if cx.theme().is_dark() {
            TemaVisual::Dark
        } else {
            TemaVisual::Light
        };

        let primera_moneda = store.read(cx).monedas().first().map(|m| m.codigo.clone());

        Self {
            store,
            pestana: PestanaConfig::Apariencia,
            tema: tema_inicial,
            fuente_ui: "Predeterminada".into(),
            fuente_mono: "Predeterminada".into(),
            tamano_fuente: TamanoFuente::Normal,
            estilo_bordes: EstiloBordes::Estandar,
            sidebar_colapsada_inicio: false,
            formato_fecha: FormatoFecha::Iso,
            formato_numero: FormatoNumero::PuntoDecimal,
            moneda_predeterminada: primera_moneda,
            vista_inicial: VistaInicial::Resumen,
            nueva_db_input,
        }
    }

    fn render_pestanas(&self, cx: &Context<Self>) -> impl IntoElement {
        let actual = self.pestana;
        h_flex()
            .w_full()
            .gap_2()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                toggle_button(
                    "cfg-tab-apariencia",
                    "Apariencia",
                    Some(IconName::Palette),
                    actual == PestanaConfig::Apariencia,
                    cx.listener(|this, _, _, cx| {
                        this.pestana = PestanaConfig::Apariencia;
                        cx.notify();
                    }),
                )
                .small(),
            )
            .child(
                toggle_button(
                    "cfg-tab-formato",
                    "Formato y general",
                    Some(IconName::SlidersHorizontal),
                    actual == PestanaConfig::Formato,
                    cx.listener(|this, _, _, cx| {
                        this.pestana = PestanaConfig::Formato;
                        cx.notify();
                    }),
                )
                .small(),
            )
            .child(
                toggle_button(
                    "cfg-tab-dbs",
                    "Bases de datos",
                    Some(IconName::Database),
                    actual == PestanaConfig::BasesDeDatos,
                    cx.listener(|this, _, _, cx| {
                        this.pestana = PestanaConfig::BasesDeDatos;
                        cx.notify();
                    }),
                )
                .small(),
            )
    }

    fn render_apariencia(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tema_actual = self.tema;
        let tamano_actual = self.tamano_fuente;
        let bordes_actual = self.estilo_bordes;
        let sidebar_colapsada = self.sidebar_colapsada_inicio;
        let fuente_ui_actual = self.fuente_ui.clone();
        let fuente_mono_actual = self.fuente_mono.clone();

        let fuentes_ui_demo: [&str; 3] = ["Predeterminada", "Inter (embebida)", "Personalizada (.ttf)"];
        let fuentes_mono_demo: [&str; 2] = ["Predeterminada", "JetBrains Mono (embebida)"];

        v_flex()
            .gap_4()
            .child(form_field(
                "Tema / Paleta de colores",
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(TemaVisual::TODOS.into_iter().enumerate().map(|(i, t)| {
                        toggle_button(
                            ("cfg-tema", i),
                            t.etiqueta(),
                            None,
                            tema_actual == t,
                            cx.listener(move |this, _, _, cx| {
                                this.tema = t;
                                cx.notify();
                            }),
                        )
                        .small()
                    })),
                cx,
            ))
            .child(form_field(
                "Fuente de interfaz (UI)",
                v_flex()
                    .gap_2()
                    .child(h_flex().flex_wrap().gap_2().children(
                        fuentes_ui_demo.into_iter().enumerate().map(|(i, nombre)| {
                            let seleccionado = fuente_ui_actual.as_ref() == nombre;
                            toggle_button(
                                ("cfg-fuente-ui", i),
                                nombre,
                                None,
                                seleccionado,
                                cx.listener(move |this, _, _, cx| {
                                    this.fuente_ui = nombre.into();
                                    cx.notify();
                                }),
                            )
                            .small()
                        }),
                    ))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("cfg-abrir-fuentes")
                                    .outline()
                                    .small()
                                    .icon(IconName::FolderOpen)
                                    .label("Abrir carpeta de fuentes")
                                    .on_click(|_, _, _| {}),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Coloca archivos .ttf aquí para añadir tus propias fuentes."),
                            ),
                    ),
                cx,
            ))
            .child(form_field(
                "Fuente monoespaciada (montos y fechas)",
                h_flex().flex_wrap().gap_2().children(
                    fuentes_mono_demo.into_iter().enumerate().map(|(i, nombre)| {
                        let seleccionado = fuente_mono_actual.as_ref() == nombre;
                        toggle_button(
                            ("cfg-fuente-mono", i),
                            nombre,
                            None,
                            seleccionado,
                            cx.listener(move |this, _, _, cx| {
                                this.fuente_mono = nombre.into();
                                cx.notify();
                            }),
                        )
                        .small()
                    }),
                ),
                cx,
            ))
            .child(form_field(
                "Tamaño de fuente base",
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(TamanoFuente::TODOS.into_iter().enumerate().map(|(i, sz)| {
                        toggle_button(
                            ("cfg-font-size", i),
                            sz.etiqueta(),
                            None,
                            tamano_actual == sz,
                            cx.listener(move |this, _, _, cx| {
                                this.tamano_fuente = sz;
                                cx.notify();
                            }),
                        )
                        .small()
                    })),
                cx,
            ))
            .child(form_field(
                "Estilo de bordes",
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(EstiloBordes::TODOS.into_iter().enumerate().map(|(i, b)| {
                        toggle_button(
                            ("cfg-bordes", i),
                            b.etiqueta(),
                            None,
                            bordes_actual == b,
                            cx.listener(move |this, _, _, cx| {
                                this.estilo_bordes = b;
                                cx.notify();
                            }),
                        )
                        .small()
                    })),
                cx,
            ))
            .child(form_field(
                "Barra lateral colapsada al iniciar",
                h_flex()
                    .gap_2()
                    .child(
                        toggle_button(
                            "cfg-sidebar-no",
                            "Expandida",
                            None,
                            !sidebar_colapsada,
                            cx.listener(|this, _, _, cx| {
                                this.sidebar_colapsada_inicio = false;
                                cx.notify();
                            }),
                        )
                        .small(),
                    )
                    .child(
                        toggle_button(
                            "cfg-sidebar-si",
                            "Colapsada",
                            None,
                            sidebar_colapsada,
                            cx.listener(|this, _, _, cx| {
                                this.sidebar_colapsada_inicio = true;
                                cx.notify();
                            }),
                        )
                        .small(),
                    ),
                cx,
            ))
    }

    fn render_formato(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let formato_fecha = self.formato_fecha;
        let formato_numero = self.formato_numero;
        let vista_inicial = self.vista_inicial;
        let moneda_sel = self.moneda_predeterminada.clone();
        let monedas: Vec<String> = self
            .store
            .read(cx)
            .monedas()
            .iter()
            .map(|m| m.codigo.clone())
            .collect();

        v_flex()
            .gap_4()
            .child(form_field(
                "Formato de fecha",
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(FormatoFecha::TODOS.into_iter().enumerate().map(|(i, f)| {
                        toggle_button(
                            ("cfg-fecha", i),
                            f.etiqueta(),
                            None,
                            formato_fecha == f,
                            cx.listener(move |this, _, _, cx| {
                                this.formato_fecha = f;
                                cx.notify();
                            }),
                        )
                        .small()
                    })),
                cx,
            ))
            .child(form_field(
                "Formato numérico",
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(FormatoNumero::TODOS.into_iter().enumerate().map(|(i, f)| {
                        toggle_button(
                            ("cfg-numero", i),
                            f.etiqueta(),
                            None,
                            formato_numero == f,
                            cx.listener(move |this, _, _, cx| {
                                this.formato_numero = f;
                                cx.notify();
                            }),
                        )
                        .small()
                    })),
                cx,
            ))
            .child(form_field(
                "Moneda predeterminada",
                if monedas.is_empty() {
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("No hay monedas registradas todavía.")
                        .into_any_element()
                } else {
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .children(monedas.into_iter().enumerate().map(|(i, codigo)| {
                            let seleccionado = moneda_sel.as_deref() == Some(codigo.as_str());
                            let codigo_click = codigo.clone();
                            toggle_button(
                                ("cfg-moneda", i),
                                codigo,
                                None,
                                seleccionado,
                                cx.listener(move |this, _, _, cx| {
                                    this.moneda_predeterminada = Some(codigo_click.clone());
                                    cx.notify();
                                }),
                            )
                            .small()
                        }))
                        .into_any_element()
                },
                cx,
            ))
            .child(form_field(
                "Vista inicial al abrir la aplicación",
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(VistaInicial::TODAS.into_iter().enumerate().map(|(i, v)| {
                        toggle_button(
                            ("cfg-vista-inicial", i),
                            v.etiqueta(),
                            None,
                            vista_inicial == v,
                            cx.listener(move |this, _, _, cx| {
                                this.vista_inicial = v;
                                cx.notify();
                            }),
                        )
                        .small()
                    })),
                cx,
            ))
    }

    fn render_bases_de_datos(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let ruta_activa = self.store.read(cx).ruta_db().to_string();

        v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .p_3()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary)
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(theme.muted_foreground)
                            .child("Base de datos activa"),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(IconName::Database).size_4())
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(theme.foreground)
                                    .child(ruta_activa.clone()),
                            ),
                    ),
            )
            .child(form_field(
                "Bases de datos disponibles",
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_2()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Icon::new(IconName::Database).size_4())
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme.foreground)
                                            .child(ruta_activa),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("cfg-db-activa-badge")
                                            .primary()
                                            .small()
                                            .label("Activa")
                                            .on_click(|_, _, _| {}),
                                    )
                                    .child(
                                        Button::new("cfg-db-eliminar-0")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Trash)
                                            .disabled(true)
                                            .on_click(|_, _, _| {}),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Aquí aparecerán las bases de datos almacenadas en el directorio de la aplicación para cambiar entre ellas o eliminarlas."),
                    ),
                cx,
            ))
            .child(form_field(
                "Crear nueva base de datos",
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.nueva_db_input)))
                    .child(
                        Button::new("cfg-db-crear")
                            .primary()
                            .icon(IconName::Plus)
                            .label("Crear")
                            .on_click(|_, _, _| {}),
                    ),
                cx,
            ))
    }
}

impl Render for ConfiguracionModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .gap_4()
            .child(self.render_pestanas(cx))
            .child(
                v_flex()
                    .max_h(px(420.))
                    .overflow_y_scrollbar()
                    .pr_1()
                    .when(self.pestana == PestanaConfig::Apariencia, |el| {
                        el.child(self.render_apariencia(cx))
                    })
                    .when(self.pestana == PestanaConfig::Formato, |el| {
                        el.child(self.render_formato(cx))
                    })
                    .when(self.pestana == PestanaConfig::BasesDeDatos, |el| {
                        el.child(self.render_bases_de_datos(cx))
                    }),
            )
    }
}

pub fn abrir_dialog_configuracion(
    store: Entity<AppStore>,
    window: &mut Window,
    cx: &mut App,
) {
    let modal = cx.new(|cx| ConfiguracionModal::new(store, window, cx));

    window.open_dialog(cx, move |dialog, _window, _cx| {
        dialog
            .title("Configuración")
            .w(px(640.))
            .child(modal.clone())
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cfg-cerrar")
                            .outline()
                            .label("Cerrar")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("cfg-guardar")
                            .primary()
                            .label("Guardar cambios")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
}
