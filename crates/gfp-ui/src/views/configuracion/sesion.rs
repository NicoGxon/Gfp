use gfp_config::{AparienciaConfig, Configuracion, RegistroConfig};
use gpui_kit::component::theme::Theme;
use gpui_kit::{Context, Entity, Subscription};

use crate::apariencia::aplicar_apariencia;
use crate::store::{AppStore, AppStoreEvent};

/// El borrador nunca modifica el estado persistente hasta confirmar.
/// El tema capturado incluye los atributos de GPUI ajenos al archivo TOML.
pub(super) struct SesionConfiguracion {
    borrador: Configuracion,
    tema_anterior: Option<Theme>,
    _subscription: Option<Subscription>,
}

impl SesionConfiguracion {
    pub fn new(mut borrador: Configuracion, monedas: &[String]) -> Self {
        reconciliar_moneda(&mut borrador, monedas);
        Self {
            borrador,
            tema_anterior: None,
            _subscription: None,
        }
    }

    pub fn con_store(
        borrador: Configuracion,
        store: &Entity<AppStore>,
        cx: &mut Context<Self>,
    ) -> Self {
        let monedas: Vec<_> = store
            .read(cx)
            .monedas()
            .iter()
            .map(|m| m.codigo.clone())
            .collect();
        let mut sesion = Self::new(borrador, &monedas);
        sesion._subscription = Some(cx.subscribe(
            store,
            |this, store, event: &AppStoreEvent, cx| {
                if *event == AppStoreEvent::BaseDatosCambiada {
                    let monedas: Vec<_> = store
                        .read(cx)
                        .monedas()
                        .iter()
                        .map(|m| m.codigo.clone())
                        .collect();
                    this.sincronizar_monedas(&monedas, cx);
                }
            },
        ));
        sesion
    }

    pub fn sincronizar_monedas(&mut self, monedas: &[String], cx: &mut Context<Self>) {
        reconciliar_moneda(&mut self.borrador, monedas);
        cx.notify();
    }

    pub fn borrador(&self) -> &Configuracion {
        &self.borrador
    }

    fn editar(&mut self, cambio: impl FnOnce(&mut Configuracion)) -> bool {
        let mut anterior = self.borrador.apariencia.clone();
        cambio(&mut self.borrador);
        // El estado inicial de la barra no altera la ventana actual.
        anterior.sidebar_colapsada_inicio = self.borrador.apariencia.sidebar_colapsada_inicio;
        anterior != self.borrador.apariencia
    }

    pub fn actualizar(&mut self, cambio: impl FnOnce(&mut Configuracion), cx: &mut Context<Self>) {
        if self.editar(cambio) {
            self.tema_anterior
                .get_or_insert_with(|| Theme::global(cx).clone());
            aplicar_apariencia(&self.borrador.apariencia, cx);
        }
        cx.notify();
    }

    pub fn guardar(
        &mut self,
        persistir: impl FnOnce(
            AparienciaConfig,
            gfp_config::FormatoConfig,
            RegistroConfig,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        persistir(
            self.borrador.apariencia.clone(),
            self.borrador.formato.clone(),
            self.borrador.registro.clone(),
        )?;
        self.tema_anterior = None;
        Ok(())
    }

    /// GPUI notifica el cierre tanto al aceptar como al descartar el diálogo.
    /// Solo una previsualización sin confirmar necesita restauración.
    pub fn cerrar(&mut self) -> Option<Theme> {
        self.tema_anterior.take()
    }
}

fn reconciliar_moneda(borrador: &mut Configuracion, monedas: &[String]) {
    borrador.formato.moneda_predeterminada = borrador
        .formato
        .moneda_predeterminada
        .take()
        .filter(|codigo| monedas.contains(codigo))
        .or_else(|| monedas.first().cloned());
}

#[cfg(test)]
mod tests {
    use super::*;
    use gfp_config::{DiasRetencion, FormatoFecha, NivelLog};

    #[test]
    fn la_moneda_del_borrador_debe_existir_en_el_catalogo() {
        let mut config = Configuracion::default();
        config.formato.moneda_predeterminada = Some("EUR".into());
        let crear = |monedas: &[String]| {
            SesionConfiguracion::new(config.clone(), monedas)
                .borrador
                .formato
                .moneda_predeterminada
        };
        assert_eq!(crear(&[]), None);
        assert_eq!(crear(&["USD".into(), "COP".into()]).as_deref(), Some("USD"));
        assert_eq!(crear(&["USD".into(), "EUR".into()]).as_deref(), Some("EUR"));
    }

    #[test]
    fn solo_los_cambios_visuales_necesitan_previsualizacion() {
        let mut sesion = SesionConfiguracion::new(Configuracion::default(), &[]);
        assert!(!sesion.editar(|c| c.formato.formato_fecha = FormatoFecha::Latam));
        assert!(!sesion.editar(|c| c.apariencia.sidebar_colapsada_inicio = true));
        assert!(!sesion.editar(|c| c.registro.nivel = NivelLog::Debug));
        assert!(!sesion.editar(|c| c.registro.archivo_habilitado = false));
        assert!(sesion.editar(|c| c.apariencia.tema = "Neon".into()));
        assert!(!sesion.editar(|c| c.apariencia.tema = "Neon".into()));
        assert!(sesion.editar(|c| c.apariencia.fuente_ui = None));
    }

    #[test]
    fn cancelar_devuelve_una_sola_vez_el_tema_original() {
        let mut sesion = SesionConfiguracion::new(Configuracion::default(), &[]);
        let mut original = Theme::default();
        original.font_family = "Minipax".into();
        sesion.tema_anterior = Some(original);
        sesion.editar(|c| c.apariencia.fuente_ui = None);
        assert_eq!(sesion.cerrar().unwrap().font_family, "Minipax");
        assert!(sesion.cerrar().is_none());
    }

    #[test]
    fn al_guardar_se_envian_todas_las_preferencias_generales() {
        let mut sesion =
            SesionConfiguracion::new(Configuracion::default(), &["COP".into(), "USD".into()]);
        sesion.editar(|cfg| {
            cfg.formato.vista_inicial = gfp_config::VistaInicial::Cuentas;
            cfg.formato.moneda_predeterminada = Some("USD".into());
            cfg.formato.formato_fecha = FormatoFecha::Latam;
            cfg.formato.formato_numero = gfp_config::FormatoNumero::PuntoDecimal;
            cfg.registro.nivel = NivelLog::Debug;
            cfg.registro.archivo_habilitado = false;
            cfg.registro.dias_retencion = DiasRetencion::nuevo(30);
        });
        sesion
            .guardar(|_, formato, registro| {
                assert_eq!(formato.vista_inicial, gfp_config::VistaInicial::Cuentas);
                assert_eq!(formato.moneda_predeterminada.as_deref(), Some("USD"));
                assert_eq!(formato.formato_fecha, FormatoFecha::Latam);
                assert_eq!(
                    formato.formato_numero,
                    gfp_config::FormatoNumero::PuntoDecimal
                );
                assert_eq!(registro.nivel, NivelLog::Debug);
                assert!(!registro.archivo_habilitado);
                assert_eq!(registro.dias_retencion, DiasRetencion::nuevo(30));
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn solo_se_descarta_el_respaldo_al_guardar_con_exito() {
        let mut sesion = SesionConfiguracion::new(Configuracion::default(), &[]);
        sesion.tema_anterior = Some(Theme::default());
        sesion.editar(|c| c.apariencia.tema = "Neon".into());
        assert!(sesion.guardar(|_, _, _| Err("Disco lleno".into())).is_err());
        assert!(sesion.tema_anterior.is_some());
        sesion
            .guardar(|apariencia, formato, _| {
                assert_eq!(
                    formato.formato_numero,
                    gfp_config::FormatoNumero::ComaDecimal
                );
                assert_eq!(apariencia.tema, "Neon");
                Ok(())
            })
            .unwrap();
        assert!(sesion.cerrar().is_none());
    }
}
