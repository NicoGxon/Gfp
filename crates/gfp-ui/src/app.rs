use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme, Icon, Sizable, StyledExt, TitleBar};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::form::error_banner;
use crate::store::{AppStore, AppStoreEvent};
use crate::views::{
    abrir_dialog_configuracion, CatalogosView, CuentasView, MovimientosView, ResumenView,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seccion {
    Resumen,
    Movimientos,
    Cuentas,
    Catalogos,
}

impl Seccion {
    pub(crate) const TODAS: [Seccion; 4] = [
        Seccion::Resumen,
        Seccion::Movimientos,
        Seccion::Cuentas,
        Seccion::Catalogos,
    ];

    pub(crate) fn etiqueta(self) -> &'static str {
        match self {
            Seccion::Resumen => "Resumen",
            Seccion::Movimientos => "Movimientos",
            Seccion::Cuentas => "Cuentas",
            Seccion::Catalogos => "Catálogos",
        }
    }

    fn icono(self) -> IconName {
        match self {
            Seccion::Resumen => IconName::LayoutDashboard,
            Seccion::Movimientos => IconName::ArrowLeftRight,
            Seccion::Cuentas => IconName::Wallet,
            Seccion::Catalogos => IconName::Tags,
        }
    }
}

pub struct GfpApp {
    store: Entity<AppStore>,
    seccion_activa: Seccion,
    sidebar_collapsed: bool,
    resumen: Entity<ResumenView>,
    movimientos: Entity<MovimientosView>,
    cuentas: Entity<CuentasView>,
    catalogos: Entity<CatalogosView>,
    _subscription: Subscription,
}

impl GfpApp {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let resumen = cx.new(|cx| ResumenView::new(store.clone(), cx));
        let movimientos = cx.new(|cx| MovimientosView::new(store.clone(), cx));
        let cuentas = cx.new(|cx| CuentasView::new(store.clone(), cx));
        let catalogos = cx.new(|cx| CatalogosView::new(store.clone(), cx));

        let subscription = cx.subscribe(&store, |_this, _store, _event: &AppStoreEvent, cx| {
            cx.notify();
        });

        let sidebar_collapsed = store
            .read(cx)
            .configuracion()
            .apariencia
            .sidebar_colapsada_inicio;

        Self {
            store,
            seccion_activa: Seccion::Resumen,
            sidebar_collapsed,
            resumen,
            movimientos,
            cuentas,
            catalogos,
            _subscription: subscription,
        }
    }

    fn seleccionar(&mut self, seccion: Seccion, cx: &mut Context<Self>) {
        if self.seccion_activa != seccion {
            self.seccion_activa = seccion;
            cx.notify();
        }
    }

    fn render_contenido(&self) -> AnyElement {
        match self.seccion_activa {
            Seccion::Resumen => self.resumen.clone().into_any_element(),
            Seccion::Movimientos => self.movimientos.clone().into_any_element(),
            Seccion::Cuentas => self.cuentas.clone().into_any_element(),
            Seccion::Catalogos => self.catalogos.clone().into_any_element(),
        }
    }
}

impl Render for GfpApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let ultimo_error = self.store.read(cx).ultimo_error().map(str::to_string);
        let ruta_db = self.store.read(cx).ruta_db().to_string();
        let store_cfg = self.store.clone();
        let store_cfg_collapsed = self.store.clone();

        let menu_items = Seccion::TODAS.into_iter().map(|seccion| {
            SidebarMenuItem::new(seccion.etiqueta())
                .icon(seccion.icono())
                .active(self.seccion_activa == seccion)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.seleccionar(seccion, cx);
                }))
        });

        let sidebar = Sidebar::new("gfp-sidebar")
            .collapsed(self.sidebar_collapsed)
            .header(
                SidebarHeader::new().child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Wallet).size_5())
                                .when(!self.sidebar_collapsed, |el| {
                                    el.child(
                                        div()
                                            .text_base()
                                            .font_semibold()
                                            .text_color(theme.foreground)
                                            .child("GFP"),
                                    )
                                }),
                        )
                        .when(!self.sidebar_collapsed, |el| {
                            el.child(
                                SidebarToggleButton::new()
                                    .collapsed(self.sidebar_collapsed)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sidebar_collapsed = !this.sidebar_collapsed;
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
            )
            .child(SidebarGroup::new("Finanzas").child(SidebarMenu::new().children(menu_items)))
            .footer(
                SidebarFooter::new().child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .when(self.sidebar_collapsed, |el| {
                            el.justify_center().child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("abrir-configuracion-colapsada")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Settings)
                                            .on_click(move |_, window, cx| {
                                                abrir_dialog_configuracion(
                                                    store_cfg_collapsed.clone(),
                                                    window,
                                                    cx,
                                                );
                                            }),
                                    )
                                    .child(
                                        SidebarToggleButton::new()
                                            .collapsed(self.sidebar_collapsed)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.sidebar_collapsed = !this.sidebar_collapsed;
                                                cx.notify();
                                            })),
                                    ),
                            )
                        })
                        .when(!self.sidebar_collapsed, |el| {
                            el.child(
                                Button::new("abrir-configuracion")
                                    .ghost()
                                    .small()
                                    .icon(IconName::Settings)
                                    .label("Configuración")
                                    .on_click(move |_, window, cx| {
                                        abrir_dialog_configuracion(store_cfg.clone(), window, cx);
                                    }),
                            )
                        }),
                ),
            );

        let title_bar = TitleBar::new().child(
            h_flex()
                .items_center()
                .gap_2()
                .child(Icon::new(IconName::Wallet).size_4())
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child("GFP - Gestor de Finanzas Personales"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!("({})", ruta_db)),
                ),
        );

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(title_bar)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(sidebar)
                    .child(
                        v_flex()
                            .flex_1()
                            .size_full()
                            .p_6()
                            .gap_4()
                            .overflow_hidden()
                            .when_some(ultimo_error, |el, err| {
                                el.child(error_banner(
                                    format!("Error de base de datos: {}", err),
                                    cx,
                                ))
                            })
                            .child(self.render_contenido()),
                    ),
            )
    }
}
