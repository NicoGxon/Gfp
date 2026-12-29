use std::ffi::OsString;

use gfp_config::VistaInicial as Seccion;
use gpui_kit::assets::IconName;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarGroup, SidebarItem, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::actualizador::ActualizadorApp;
use crate::apariencia::radios_internos_ventana;
use crate::components::GfpTitleBar;
use crate::components::escala::{limite_en_viewport, rem_seguro};
use crate::components::form::error_banner;
use crate::components::title_bar::{BotonActualizacion, titulo_ventana};
use crate::store::{AppStore, AppStoreEvent};
use crate::views::{
    CatalogosView, CuentasView, MovimientosView, PresupuestoView, ResumenEvent, ResumenView,
    abrir_dialog_configuracion,
};

#[cfg(all(test, debug_assertions))]
mod tests;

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
    actualizador: Entity<ActualizadorApp>,
    seccion_activa: Seccion,
    sidebar_collapsed: bool,
    titulo_ventana_actual: String,
    resumen: Entity<ResumenView>,
    movimientos: Entity<MovimientosView>,
    presupuesto: Entity<PresupuestoView>,
    cuentas: Entity<CuentasView>,
    catalogos: Entity<CatalogosView>,
    _subscriptions: [Subscription; 3],
}

impl GfpApp {
    #[cfg(all(test, debug_assertions))]
    pub fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        Self::new_con_args(store, Vec::new(), cx)
    }

    pub fn new_con_args(
        store: Entity<AppStore>,
        args_reinicio: Vec<OsString>,
        cx: &mut Context<Self>,
    ) -> Self {
        let buscar_inicio = store
            .read(cx)
            .configuracion()
            .actualizaciones
            .buscar_al_inicio;
        let actualizador = cx.new(|cx| {
            let mut ctrl = ActualizadorApp::new(args_reinicio);
            ctrl.iniciar_busqueda_automatica(buscar_inicio, cx);
            ctrl
        });
        let resumen = cx.new(|cx| ResumenView::new(store.clone(), cx));
        let movimientos = cx.new(|cx| MovimientosView::new(store.clone(), cx));
        let presupuesto = cx.new(|cx| PresupuestoView::new(store.clone(), cx));
        let cuentas = cx.new(|cx| CuentasView::new(store.clone(), cx));
        let catalogos = cx.new(|cx| CatalogosView::new(store.clone(), cx));

        let sub_store = cx.subscribe(&store, |this, _store, event: &AppStoreEvent, cx| {
            if *event == AppStoreEvent::BaseDatosCambiada {
                this.actualizador
                    .update(cx, |actualizador, _| actualizador.limpiar_args_reinicio());
            }
            cx.notify();
        });
        let sub_actualizador = cx.observe(&actualizador, |_this, _actualizador, cx| {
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
        let titulo_ventana_actual = titulo_ventana(&store.read(cx).nombre_db());

        tracing::debug!(
            seccion_inicial = ?seccion_activa,
            sidebar_colapsada = sidebar_collapsed,
            "GfpApp inicializada"
        );

        Self {
            store,
            actualizador,
            seccion_activa,
            sidebar_collapsed,
            titulo_ventana_actual,
            resumen,
            movimientos,
            presupuesto,
            cuentas,
            catalogos,
            _subscriptions: [sub_store, sub_actualizador, sub_resumen],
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
        let nombre_db = self.store.read(cx).nombre_db();
        let ruta_db = self.store.read(cx).ruta_db().to_string();
        let titulo = titulo_ventana(&nombre_db);
        if self.titulo_ventana_actual != titulo {
            window.set_window_title(&titulo);
            self.titulo_ventana_actual = titulo;
        }
        let store_cfg = self.store.clone();
        let actualizador_cfg = self.actualizador.clone();
        let actualizador_btn = self.actualizador.clone();
        let boton_actualizacion = {
            let estado = self.actualizador.read(cx).estado();
            estado.disponible().map(|info| {
                BotonActualizacion::new(
                    info.tag.clone(),
                    estado.esta_actualizando(),
                    move |window, cx| {
                        actualizador_btn.update(cx, |a, cx| a.aplicar_y_reiniciar(window, cx));
                    },
                )
            })
        };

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
                abrir_dialog_configuracion(store_cfg.clone(), actualizador_cfg.clone(), window, cx);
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
        let radios_ventana = radios_internos_ventana(window, cx);
        let sidebar = Sidebar::new("gfp-sidebar")
            .w(ancho_sidebar)
            .rounded_bl(radios_ventana.bottom_left)
            .collapsed(self.sidebar_collapsed)
            .header(despliegue)
            .child(SidebarGroup::new("Finanzas").child(SidebarMenu::new().children(menu_items)))
            .footer(configuracion);

        let theme = cx.theme();
        let title_bar = GfpTitleBar::new(nombre_db, ruta_db).actualizacion(boton_actualizacion);

        v_flex()
            .size_full()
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
