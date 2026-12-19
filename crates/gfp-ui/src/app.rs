use gfp_config::VistaInicial as Seccion;
use gpui_kit::assets::IconName;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarGroup, SidebarItem, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme, Icon, StyledExt, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::escala::{limite_en_viewport, rem_seguro};
use crate::components::form::error_banner;
use crate::store::{AppStore, AppStoreEvent};
use crate::views::{
    CatalogosView, CuentasView, MovimientosView, PresupuestoView, ResumenEvent, ResumenView,
    abrir_dialog_configuracion,
};

#[cfg(all(test, debug_assertions))]
mod tests;

const LOGO_GFP_SVG: &[u8] =
    include_bytes!("../../../assets/logos/gfp-firma-verde-marfil-simbolo.svg");

fn icono_seccion(seccion: Seccion) -> IconName {
    match seccion {
        Seccion::Resumen => IconName::LayoutDashboard,
        Seccion::Movimientos => IconName::ArrowLeftRight,
        Seccion::Presupuesto => IconName::ChartPie,
        Seccion::Cuentas => IconName::Wallet,
        Seccion::Catalogos => IconName::Tags,
    }
}

pub struct GfpApp {
    store: Entity<AppStore>,
    seccion_activa: Seccion,
    sidebar_collapsed: bool,
    resumen: Entity<ResumenView>,
    movimientos: Entity<MovimientosView>,
    presupuesto: Entity<PresupuestoView>,
    cuentas: Entity<CuentasView>,
    catalogos: Entity<CatalogosView>,
    _subscriptions: [Subscription; 2],
}

impl GfpApp {
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let resumen = cx.new(|cx| ResumenView::new(store.clone(), cx));
        let movimientos = cx.new(|cx| MovimientosView::new(store.clone(), cx));
        let presupuesto = cx.new(|cx| PresupuestoView::new(store.clone(), cx));
        let cuentas = cx.new(|cx| CuentasView::new(store.clone(), cx));
        let catalogos = cx.new(|cx| CatalogosView::new(store.clone(), cx));

        let sub_store = cx.subscribe(&store, |_this, _store, _event: &AppStoreEvent, cx| {
            cx.notify();
        });
        let sub_resumen =
            cx.subscribe(
                &resumen,
                |this, _resumen, event: &ResumenEvent, cx| match event {
                    ResumenEvent::IrAPresupuesto(filtro) => {
                        tracing::debug!(
                            periodo = %filtro.periodo,
                            moneda = %filtro.codigo_moneda,
                            "Navegación desde Resumen hacia Presupuesto"
                        );
                        this.presupuesto
                            .update(cx, |vista, cx| vista.abrir_mes(filtro, cx));
                        this.seleccionar(Seccion::Presupuesto, cx);
                    }
                    ResumenEvent::IrAMovimientos(filtro) => {
                        tracing::debug!(
                            periodo = %filtro.mes.periodo,
                            moneda = %filtro.mes.codigo_moneda,
                            solo_pendientes = filtro.solo_pendientes,
                            "Navegación desde Resumen hacia Movimientos"
                        );
                        this.movimientos
                            .update(cx, |vista, cx| vista.abrir_filtrados(filtro, cx));
                        this.seleccionar(Seccion::Movimientos, cx);
                    }
                },
            );

        let seccion_activa = store.read(cx).configuracion().formato.vista_inicial;
        let sidebar_collapsed = store
            .read(cx)
            .configuracion()
            .apariencia
            .sidebar_colapsada_inicio;

        tracing::debug!(
            seccion_inicial = ?seccion_activa,
            sidebar_colapsada = sidebar_collapsed,
            "GfpApp inicializada"
        );

        Self {
            store,
            seccion_activa,
            sidebar_collapsed,
            resumen,
            movimientos,
            presupuesto,
            cuentas,
            catalogos,
            _subscriptions: [sub_store, sub_resumen],
        }
    }

    fn seleccionar(&mut self, seccion: Seccion, cx: &mut Context<Self>) {
        if self.seccion_activa != seccion {
            let anterior = self.seccion_activa;
            self.seccion_activa = seccion;
            tracing::debug!(desde = ?anterior, hacia = ?seccion, "Cambio de sección");
            cx.notify();
        }
    }

    fn render_contenido(&self) -> AnyElement {
        match self.seccion_activa {
            Seccion::Resumen => self.resumen.clone().into_any_element(),
            Seccion::Movimientos => self.movimientos.clone().into_any_element(),
            Seccion::Presupuesto => self.presupuesto.clone().into_any_element(),
            Seccion::Cuentas => self.cuentas.clone().into_any_element(),
            Seccion::Catalogos => self.catalogos.clone().into_any_element(),
        }
    }
}

impl Render for GfpApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ultimo_error = self.store.read(cx).ultimo_error().map(str::to_string);
        let ruta_db = self.store.read(cx).ruta_db().to_string();
        let store_cfg = self.store.clone();

        let (etiqueta, icono) = if self.sidebar_collapsed {
            ("Expandir barra lateral", IconName::PanelLeftOpen)
        } else {
            ("GFP", IconName::PanelLeftClose)
        };
        let despliegue = SidebarMenuItem::new(etiqueta)
            .icon(icono)
            .collapsed(self.sidebar_collapsed)
            .on_click(cx.listener(|this, _, _, cx| {
                this.sidebar_collapsed = !this.sidebar_collapsed;
                cx.notify();
            }))
            .render("alternar-barra", window, cx)
            .into_any_element();
        let configuracion = SidebarMenuItem::new("Configuración")
            .icon(IconName::Settings)
            .collapsed(self.sidebar_collapsed)
            .on_click(move |_, window, cx| {
                abrir_dialog_configuracion(store_cfg.clone(), window, cx);
            })
            .render("abrir-configuracion", window, cx)
            .into_any_element();

        let menu_items = Seccion::TODAS.into_iter().map(|seccion| {
            SidebarMenuItem::new(seccion.etiqueta())
                .icon(icono_seccion(seccion))
                .active(self.seccion_activa == seccion)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.seleccionar(seccion, cx);
                }))
        });

        let rem = rem_seguro(window.rem_size());
        let limite_sidebar = limite_en_viewport(window.viewport_size().width, 0.3, px(160.));
        let ancho_sidebar = rems(15.5).to_pixels(rem).min(limite_sidebar).max(px(1.));
        let sidebar = Sidebar::new("gfp-sidebar")
            .w(ancho_sidebar)
            .collapsed(self.sidebar_collapsed)
            .header(despliegue)
            .child(SidebarGroup::new("Finanzas").child(SidebarMenu::new().children(menu_items)))
            .footer(configuracion);

        let theme = cx.theme();
        let title_bar = TitleBar::new().child(
            h_flex()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .items_center()
                .gap_2()
                .child(
                    h_flex()
                        .debug_selector(|| "gfp-logo".into())
                        .size(px(22.))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(theme.radius)
                        .bg(theme.primary)
                        .child(
                            Icon::default()
                                .data(LOGO_GFP_SVG)
                                .size(px(18.))
                                .text_color(theme.primary_foreground),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child("GFP - Gestor de Finanzas Personales"),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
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
                h_flex().flex_1().min_h_0().w_full().child(sidebar).child(
                    v_flex()
                        .flex_1()
                        .size_full()
                        .p_6()
                        .gap_4()
                        .overflow_hidden()
                        .when_some(ultimo_error, |el, err| {
                            el.child(error_banner(format!("Error de base de datos: {}", err), cx))
                        })
                        .child(self.render_contenido()),
                ),
            )
    }
}
