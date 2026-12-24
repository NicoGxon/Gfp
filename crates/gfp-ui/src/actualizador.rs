use std::ffi::OsString;

use gfp_updater::{ActualizacionDisponible, ResultadoBusqueda};
use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

const VERSION_ACTUAL: &str = env!("CARGO_PKG_VERSION");

/// Estado reactivo del ciclo de detección e instalación de actualizaciones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoActualizacion {
    Inactivo,
    Comprobando,
    AlDia,
    Disponible(ActualizacionDisponible),
    Actualizando(ActualizacionDisponible),
}

impl EstadoActualizacion {
    pub fn disponible(&self) -> Option<&ActualizacionDisponible> {
        match self {
            Self::Disponible(info) | Self::Actualizando(info) => Some(info),
            _ => None,
        }
    }

    pub fn esta_actualizando(&self) -> bool {
        matches!(self, Self::Actualizando(_))
    }

    pub fn esta_comprobando(&self) -> bool {
        matches!(self, Self::Comprobando)
    }
}

/// Controlador de actualizaciones observado por la barra de título y Configuración → General.
pub struct ActualizadorApp {
    estado: EstadoActualizacion,
    args_reinicio: Vec<OsString>,
    _tarea_activa: Option<Task<()>>,
}

impl ActualizadorApp {
    pub fn new(args_reinicio: Vec<OsString>) -> Self {
        Self {
            estado: EstadoActualizacion::Inactivo,
            args_reinicio,
            _tarea_activa: None,
        }
    }

    pub fn estado(&self) -> &EstadoActualizacion {
        &self.estado
    }

    pub fn version_actual() -> &'static str {
        VERSION_ACTUAL
    }

    /// Inicia la búsqueda silenciosa al arrancar la aplicación si la configuración y el entorno lo permiten.
    pub fn iniciar_busqueda_automatica(
        &mut self,
        habilitar_en_config: bool,
        cx: &mut Context<Self>,
    ) {
        if !habilitar_en_config || !gfp_updater::debe_buscar_al_inicio() {
            return;
        }
        if !matches!(self.estado, EstadoActualizacion::Inactivo) {
            return;
        }

        self.estado = EstadoActualizacion::Comprobando;
        cx.notify();

        let tarea = cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_executor()
                .spawn(async move { gfp_updater::buscar_actualizacion(VERSION_ACTUAL) })
                .await;

            let _ = this.update(cx, |actualizador, cx| {
                actualizador._tarea_activa = None;
                match resultado {
                    Ok(ResultadoBusqueda::Disponible(info)) => {
                        tracing::info!(
                            actual = VERSION_ACTUAL,
                            nueva = %info.version,
                            "Nueva versión de GFP disponible"
                        );
                        actualizador.estado = EstadoActualizacion::Disponible(info);
                    }
                    Ok(ResultadoBusqueda::Actualizado) => {
                        tracing::debug!(version = VERSION_ACTUAL, "GFP está actualizado");
                        actualizador.estado = EstadoActualizacion::AlDia;
                    }
                    Err(err) => {
                        tracing::debug!(
                            error = %err,
                            "Comprobación automática de actualizaciones omitida"
                        );
                        actualizador.estado = EstadoActualizacion::Inactivo;
                    }
                }
                cx.notify();
            });
        });

        self._tarea_activa = Some(tarea);
    }

    /// Ejecuta una búsqueda manual solicitada por el usuario y notifica el resultado en ventana.
    pub fn buscar_ahora(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.estado.esta_comprobando() || self.estado.esta_actualizando() {
            return;
        }

        self.estado = EstadoActualizacion::Comprobando;
        cx.notify();

        let tarea = cx.spawn_in(window, async move |this, cx| {
            let resultado = cx
                .background_executor()
                .spawn(async move { gfp_updater::buscar_actualizacion(VERSION_ACTUAL) })
                .await;

            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |actualizador, cx| {
                    actualizador._tarea_activa = None;
                    match resultado {
                        Ok(ResultadoBusqueda::Disponible(info)) => {
                            let tag = info.tag.clone();
                            actualizador.estado = EstadoActualizacion::Disponible(info);
                            window.push_notification(
                                Notification::success(format!("Nueva versión {tag} disponible.")),
                                cx,
                            );
                        }
                        Ok(ResultadoBusqueda::Actualizado) => {
                            actualizador.estado = EstadoActualizacion::AlDia;
                            window.push_notification(
                                Notification::info(format!(
                                    "Ya tienes la última versión (v{VERSION_ACTUAL})."
                                )),
                                cx,
                            );
                        }
                        Err(err) => {
                            tracing::warn!(error = %err, "Error en búsqueda manual de actualizaciones");
                            actualizador.estado = EstadoActualizacion::Inactivo;
                            window.push_notification(Notification::error(err.to_string()), cx);
                        }
                    }
                    cx.notify();
                });
            });
        });

        self._tarea_activa = Some(tarea);
    }

    /// Descarga, verifica e instala la versión disponible y reinicia GFP limpiamente.
    pub fn aplicar_y_reiniciar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let EstadoActualizacion::Disponible(info) = self.estado.clone() else {
            return;
        };

        self.estado = EstadoActualizacion::Actualizando(info.clone());
        cx.notify();

        let args_reinicio = self.args_reinicio.clone();
        let ruta_original = gfp_updater::ruta_ejecutable_actual();

        let tarea = cx.spawn_in(window, async move |this, cx| {
            let info_instalacion = info.clone();
            let resultado = cx
                .background_executor()
                .spawn(async move { gfp_updater::instalar_actualizacion(&info_instalacion) })
                .await;

            let _ = cx.update(|window, cx| match resultado {
                Ok(instalado) => {
                    let ruta_reinicio = ruta_original.unwrap_or(instalado.ruta_binario);
                    tracing::info!(
                        version = %instalado.version_instalada,
                        ruta = %ruta_reinicio.display(),
                        "Reiniciando GFP tras instalar actualización"
                    );
                    cx.set_restart_path(ruta_reinicio);
                    cx.set_restart_arguments(args_reinicio);
                    cx.restart();
                }
                Err(err) => {
                    tracing::error!(error = %err, "No se pudo completar la actualización");
                    let _ = this.update(cx, |actualizador, cx| {
                        actualizador._tarea_activa = None;
                        actualizador.estado = EstadoActualizacion::Disponible(info);
                        cx.notify();
                    });
                    window.push_notification(Notification::error(err.to_string()), cx);
                }
            });
        });

        self._tarea_activa = Some(tarea);
    }

    #[cfg(test)]
    pub(crate) fn establecer_estado_prueba(
        &mut self,
        estado: EstadoActualizacion,
        cx: &mut Context<Self>,
    ) {
        self.estado = estado;
        cx.notify();
    }
}
