use std::ffi::OsString;
use std::sync::Arc;

use gfp_updater::{
    ActualizacionDisponible, ErrorActualizacion, ResultadoBusqueda, ResultadoInstalacion,
};
use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use crate::VERSION_APP;

/// Puerto inyectable que abstrae las operaciones de `gfp_updater` para permitir pruebas sin red ni disco.
pub(crate) trait BackendActualizacion: Send + Sync + 'static {
    fn debe_buscar_al_inicio(&self) -> bool;
    fn buscar(&self, version_actual: &str) -> Result<ResultadoBusqueda, ErrorActualizacion>;
    fn instalar(
        &self,
        info: &ActualizacionDisponible,
    ) -> Result<ResultadoInstalacion, ErrorActualizacion>;
}

struct BackendReal;

impl BackendActualizacion for BackendReal {
    fn debe_buscar_al_inicio(&self) -> bool {
        gfp_updater::debe_buscar_al_inicio()
    }

    fn buscar(&self, version_actual: &str) -> Result<ResultadoBusqueda, ErrorActualizacion> {
        gfp_updater::buscar_actualizacion(version_actual)
    }

    fn instalar(
        &self,
        info: &ActualizacionDisponible,
    ) -> Result<ResultadoInstalacion, ErrorActualizacion> {
        gfp_updater::instalar_actualizacion(info)
    }
}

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
    backend: Arc<dyn BackendActualizacion>,
    _tarea_activa: Option<Task<()>>,
}

impl ActualizadorApp {
    pub fn new(args_reinicio: Vec<OsString>) -> Self {
        Self::con_backend(args_reinicio, Arc::new(BackendReal))
    }

    pub(crate) fn con_backend(
        args_reinicio: Vec<OsString>,
        backend: Arc<dyn BackendActualizacion>,
    ) -> Self {
        Self {
            estado: EstadoActualizacion::Inactivo,
            args_reinicio,
            backend,
            _tarea_activa: None,
        }
    }

    pub fn estado(&self) -> &EstadoActualizacion {
        &self.estado
    }

    /// Descarta los argumentos CLI de reinicio cuando el usuario cambia de base dentro de la sesión,
    /// de modo que un reinicio posterior abra la base activa persistida en `config.toml`.
    pub fn limpiar_args_reinicio(&mut self) {
        self.args_reinicio.clear();
    }

    /// Inicia la búsqueda silenciosa al arrancar la aplicación si la configuración y el entorno lo permiten.
    pub fn iniciar_busqueda_automatica(
        &mut self,
        habilitar_en_config: bool,
        cx: &mut Context<Self>,
    ) {
        if !habilitar_en_config || !self.backend.debe_buscar_al_inicio() {
            return;
        }
        if !matches!(self.estado, EstadoActualizacion::Inactivo) {
            return;
        }

        let estado_previo = self.estado.clone();
        let backend = self.backend.clone();
        self.estado = EstadoActualizacion::Comprobando;
        cx.notify();

        let tarea = cx.spawn(async move |this, cx| {
            let resultado = cx
                .background_executor()
                .spawn(async move { backend.buscar(VERSION_APP) })
                .await;

            let _ = this.update(cx, |actualizador, cx| {
                actualizador.aplicar_resultado_busqueda(estado_previo, resultado, false);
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

        let estado_previo = self.estado.clone();
        let backend = self.backend.clone();
        self.estado = EstadoActualizacion::Comprobando;
        cx.notify();

        let tarea = cx.spawn_in(window, async move |this, cx| {
            let resultado = cx
                .background_executor()
                .spawn(async move { backend.buscar(VERSION_APP) })
                .await;

            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |actualizador, cx| {
                    if let Some(notificacion) =
                        actualizador.aplicar_resultado_busqueda(estado_previo, resultado, true)
                    {
                        window.push_notification(notificacion, cx);
                    }
                    cx.notify();
                });
            });
        });

        self._tarea_activa = Some(tarea);
    }

    fn aplicar_resultado_busqueda(
        &mut self,
        estado_previo: EstadoActualizacion,
        resultado: Result<ResultadoBusqueda, ErrorActualizacion>,
        manual: bool,
    ) -> Option<Notification> {
        self._tarea_activa = None;
        match resultado {
            Ok(ResultadoBusqueda::Disponible(info)) => {
                tracing::info!(
                    actual = VERSION_APP,
                    nueva = %info.version,
                    "Nueva versión de GFP disponible"
                );
                let tag = info.tag.clone();
                self.estado = EstadoActualizacion::Disponible(info);
                manual.then(|| Notification::success(format!("Nueva versión {tag} disponible.")))
            }
            Ok(ResultadoBusqueda::Actualizado) => {
                tracing::debug!(version = VERSION_APP, "GFP está actualizado");
                self.estado = EstadoActualizacion::AlDia;
                manual.then(|| {
                    Notification::info(format!("Ya tienes la última versión (v{VERSION_APP})."))
                })
            }
            Err(err) => {
                let restaurado = match estado_previo {
                    EstadoActualizacion::Comprobando => EstadoActualizacion::Inactivo,
                    otro => otro,
                };
                self.estado = restaurado;
                if manual {
                    tracing::warn!(error = %err, "Error en búsqueda manual de actualizaciones");
                    Some(Notification::error(err.to_string()))
                } else {
                    tracing::debug!(
                        error = %err,
                        "Comprobación automática de actualizaciones omitida"
                    );
                    None
                }
            }
        }
    }

    /// Descarga, verifica e instala la versión disponible y reinicia GFP limpiamente.
    pub fn aplicar_y_reiniciar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let EstadoActualizacion::Disponible(info) = self.estado.clone() else {
            return;
        };

        self.estado = EstadoActualizacion::Actualizando(info.clone());
        cx.notify();

        let args_reinicio = self.args_reinicio.clone();
        let backend = self.backend.clone();

        let tarea = cx.spawn_in(window, async move |this, cx| {
            let info_instalacion = info.clone();
            let resultado = cx
                .background_executor()
                .spawn(async move { backend.instalar(&info_instalacion) })
                .await;

            let _ = cx.update(|window, cx| match resultado {
                Ok(instalado) => {
                    tracing::info!(
                        version = %instalado.version_instalada,
                        ruta = %instalado.ruta_binario.display(),
                        "Reiniciando GFP tras instalar actualización"
                    );
                    cx.set_restart_path(instalado.ruta_binario);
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

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use gpui_kit::component::Root;
    use gpui_kit::{AppContext, TestAppContext};

    use super::{
        ActualizacionDisponible, ActualizadorApp, BackendActualizacion, ErrorActualizacion,
        EstadoActualizacion, ResultadoBusqueda, ResultadoInstalacion,
    };
    use std::sync::Arc;

    struct BackendSimulado {
        permitir_inicio: bool,
        respuestas_busqueda: Mutex<VecDeque<Result<ResultadoBusqueda, ErrorActualizacion>>>,
        respuestas_instalacion: Mutex<VecDeque<Result<ResultadoInstalacion, ErrorActualizacion>>>,
        llamadas_busqueda: AtomicUsize,
        llamadas_instalacion: AtomicUsize,
    }

    impl BackendSimulado {
        fn nuevo(
            permitir_inicio: bool,
            busquedas: Vec<Result<ResultadoBusqueda, ErrorActualizacion>>,
            instalaciones: Vec<Result<ResultadoInstalacion, ErrorActualizacion>>,
        ) -> Arc<Self> {
            Arc::new(Self {
                permitir_inicio,
                respuestas_busqueda: Mutex::new(busquedas.into()),
                respuestas_instalacion: Mutex::new(instalaciones.into()),
                llamadas_busqueda: AtomicUsize::new(0),
                llamadas_instalacion: AtomicUsize::new(0),
            })
        }
    }

    impl BackendActualizacion for BackendSimulado {
        fn debe_buscar_al_inicio(&self) -> bool {
            self.permitir_inicio
        }

        fn buscar(&self, _version_actual: &str) -> Result<ResultadoBusqueda, ErrorActualizacion> {
            self.llamadas_busqueda.fetch_add(1, Ordering::SeqCst);
            self.respuestas_busqueda
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(ResultadoBusqueda::Actualizado))
        }

        fn instalar(
            &self,
            _info: &ActualizacionDisponible,
        ) -> Result<ResultadoInstalacion, ErrorActualizacion> {
            self.llamadas_instalacion.fetch_add(1, Ordering::SeqCst);
            self.respuestas_instalacion
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Err(ErrorActualizacion::Red("sin respuesta configurada".into())))
        }
    }

    fn info_prueba(version: &str) -> ActualizacionDisponible {
        ActualizacionDisponible {
            version: version.into(),
            tag: format!("v{version}"),
            url_descarga: format!(
                "https://github.com/NicoGxon/Gfp/releases/download/v{version}/gfp.tar.gz"
            ),
            sha256: "a".repeat(64),
            tamano_bytes: Some(1024),
            url_notas: None,
        }
    }

    #[gpui_kit::test]
    fn busqueda_automatica_respeta_config_entorno_y_transiciones(cx: &mut TestAppContext) {
        let backend_bloqueado = BackendSimulado::nuevo(
            false,
            vec![Ok(ResultadoBusqueda::Disponible(info_prueba("0.2.0")))],
            vec![],
        );
        let ctrl_bloqueado = cx.new(|cx| {
            let mut ctrl = ActualizadorApp::con_backend(Vec::new(), backend_bloqueado.clone());
            ctrl.iniciar_busqueda_automatica(true, cx);
            ctrl
        });
        cx.run_until_parked();
        assert_eq!(
            ctrl_bloqueado.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::Inactivo
        );
        assert_eq!(backend_bloqueado.llamadas_busqueda.load(Ordering::SeqCst), 0);

        let backend_deshabilitado = BackendSimulado::nuevo(true, vec![], vec![]);
        let ctrl_deshab = cx.new(|cx| {
            let mut ctrl = ActualizadorApp::con_backend(Vec::new(), backend_deshabilitado.clone());
            ctrl.iniciar_busqueda_automatica(false, cx);
            ctrl
        });
        cx.run_until_parked();
        assert_eq!(
            ctrl_deshab.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::Inactivo
        );
        assert_eq!(
            backend_deshabilitado
                .llamadas_busqueda
                .load(Ordering::SeqCst),
            0
        );

        let info = info_prueba("0.2.0");
        let backend_ok = BackendSimulado::nuevo(
            true,
            vec![Ok(ResultadoBusqueda::Disponible(info.clone()))],
            vec![],
        );
        let ctrl_ok = cx.new(|cx| {
            let mut ctrl = ActualizadorApp::con_backend(Vec::new(), backend_ok.clone());
            ctrl.iniciar_busqueda_automatica(true, cx);
            ctrl
        });
        cx.run_until_parked();
        assert_eq!(
            ctrl_ok.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::Disponible(info)
        );
        assert_eq!(backend_ok.llamadas_busqueda.load(Ordering::SeqCst), 1);
    }

    #[gpui_kit::test]
    fn busqueda_manual_preserva_estado_previo_ante_error_y_recupera_fallo_de_instalacion(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let info = info_prueba("0.3.0");
        let backend = BackendSimulado::nuevo(
            true,
            vec![
                Ok(ResultadoBusqueda::Actualizado),
                Err(ErrorActualizacion::Red("sin conexión".into())),
                Ok(ResultadoBusqueda::Disponible(info.clone())),
                Err(ErrorActualizacion::Red("timeout".into())),
            ],
            vec![Err(ErrorActualizacion::SinPermisosEscritura(
                "/usr/local/bin/gfp".into(),
            ))],
        );

        let ctrl = cx.new(|_| ActualizadorApp::con_backend(vec!["--".into()], backend.clone()));
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let vista = cx.new(|_| gpui_kit::Empty);
            Root::new(vista, window, cx)
        });

        // 1. Primera búsqueda manual -> AlDia.
        cx.update(|window, cx| ctrl.update(cx, |c, cx| c.buscar_ahora(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            ctrl.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::AlDia
        );

        // 2. Fallo de red manual no pierde el estado AlDia previo.
        cx.update(|window, cx| ctrl.update(cx, |c, cx| c.buscar_ahora(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            ctrl.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::AlDia
        );

        // 3. Nueva búsqueda encuentra v0.3.0 -> Disponible.
        cx.update(|window, cx| ctrl.update(cx, |c, cx| c.buscar_ahora(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            ctrl.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::Disponible(info.clone())
        );

        // 4. Otro fallo manual tampoco borra la actualización ya detectada.
        cx.update(|window, cx| ctrl.update(cx, |c, cx| c.buscar_ahora(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            ctrl.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::Disponible(info.clone())
        );

        // 5. Fallo al instalar vuelve a Disponible para permitir reintento.
        cx.update(|window, cx| ctrl.update(cx, |c, cx| c.aplicar_y_reiniciar(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            ctrl.read_with(cx, |c, _| c.estado().clone()),
            EstadoActualizacion::Disponible(info)
        );
        assert_eq!(backend.llamadas_instalacion.load(Ordering::SeqCst), 1);

        // 6. limpiar_args_reinicio deja los argumentos vacíos.
        ctrl.update(cx, |c, _| c.limpiar_args_reinicio());
        assert!(ctrl.read_with(cx, |c, _| c.args_reinicio.is_empty()));
    }
}
