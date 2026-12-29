use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme, Disableable, Sizable, StyledExt, WindowExt,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::components::{ButtonEtiquetaExt, Entrada};
use crate::components::dialogs::{
    ALTO_COMPACTO, ANCHO_COMPACTO, FormularioDialog, abrir_dialog_confirmar,
    abrir_dialog_formulario,
};
use crate::components::form::{error_banner, form_field};
use crate::store::{AppStore, AppStoreEvent};

use super::campos::abrir_carpeta;

pub(super) fn pagina(store: Entity<AppStore>, window: &mut Window, cx: &mut App) -> SettingPage {
    let carpeta = store.read(cx).directorio().carpeta_databases();
    let ruta_activa = cx.new(|cx| RutaActivaView::new(store.clone(), cx));
    let lista = cx.new(|cx| ListaBasesDatosView::new(store.clone(), cx));
    let crear_view = cx.new(|cx| CrearBaseDatosView::new(store, window, cx));

    let actual = SettingItem::new(
        "Base de datos activa",
        SettingField::render(move |_, _, _| ruta_activa.clone()),
    )
    .layout(Axis::Vertical)
    .keywords([
        "bases de datos",
        "almacenamiento",
        "sqlite",
        "ruta",
        "ubicación",
    ]);

    let ubicacion = SettingGroup::new()
        .title("Almacenamiento")
        .item(actual)
        .item(abrir_carpeta("Carpeta de bases de datos", carpeta));

    let lista_item = SettingItem::render(move |_, _, _| lista.clone()).keywords([
        "bases de datos",
        "sqlite",
        "administración",
        "activar",
        "cambiar",
        "renombrar",
        "respaldar",
        "copia",
        "eliminar",
    ]);

    let crear = SettingItem::new(
        "Nueva base de datos",
        SettingField::render(move |_, _, _| crear_view.clone()),
    )
    .description("Se crea en la carpeta de bases de datos y pasa a ser la base activa.")
    .layout(Axis::Vertical)
    .keywords(["crear", "nueva", "sqlite", "administración"]);

    let administracion = SettingGroup::new()
        .title("Administración")
        .description("Los cambios en las bases de datos se aplican de inmediato.")
        .item(lista_item)
        .item(crear);

    SettingPage::new("Bases de datos")
        .icon(IconName::Database)
        .groups([ubicacion, administracion])
}

struct RutaActivaView {
    store: Entity<AppStore>,
    _subscription: Subscription,
}

impl RutaActivaView {
    fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_, _, _: &AppStoreEvent, cx| cx.notify());
        Self {
            store,
            _subscription: subscription,
        }
    }
}

impl Render for RutaActivaView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ruta = SharedString::from(self.store.read(cx).ruta_db().to_owned());
        h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(ruta.clone()),
            )
            .child(Clipboard::new("cfg-copiar-ruta").value(ruta))
    }
}

struct EntradaBaseDatos {
    ruta: PathBuf,
    nombre: String,
    activa: bool,
    gestionada: bool,
    tamano: Option<u64>,
}

struct ListaBasesDatosView {
    store: Entity<AppStore>,
    _subscription: Subscription,
}

impl ListaBasesDatosView {
    fn new(store: Entity<AppStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&store, |_, _, _: &AppStoreEvent, cx| cx.notify());
        Self {
            store,
            _subscription: subscription,
        }
    }

    fn entradas(&self, cx: &App) -> Result<Vec<EntradaBaseDatos>, String> {
        let store = self.store.read(cx);
        let directorio = store.directorio();
        let archivos = directorio
            .listar_databases()
            .map_err(|err| format!("No se pudieron listar las bases de datos: {err}"))?;

        let mut entradas = Vec::with_capacity(archivos.len() + 1);
        let mut activa_en_lista = false;

        for ruta in archivos {
            let activa = store.es_base_datos_activa(&ruta);
            if activa {
                activa_en_lista = true;
            }
            let nombre = nombre_archivo(&ruta);
            let tamano = fs::metadata(&ruta).ok().map(|m| m.len());
            entradas.push(EntradaBaseDatos {
                ruta,
                nombre,
                activa,
                gestionada: true,
                tamano,
            });
        }

        if !activa_en_lista {
            let ruta_activa = PathBuf::from(store.ruta_db());
            let nombre = nombre_archivo(&ruta_activa);
            let tamano = fs::metadata(&ruta_activa).ok().map(|m| m.len());
            entradas.insert(
                0,
                EntradaBaseDatos {
                    ruta: ruta_activa,
                    nombre,
                    activa: true,
                    gestionada: false,
                    tamano,
                },
            );
        }

        Ok(entradas)
    }
}

impl Render for ListaBasesDatosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let entradas = match self.entradas(cx) {
            Ok(lista) => lista,
            Err(err) => {
                return error_banner(err, cx).into_any_element();
            }
        };

        if entradas.is_empty() {
            return div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("No hay bases de datos en la carpeta.")
                .into_any_element();
        }

        let store = self.store.clone();
        v_flex()
            .w_full()
            .children(
                entradas
                    .into_iter()
                    .enumerate()
                    .map(|(idx, entrada)| render_fila_database(store.clone(), idx, entrada, cx)),
            )
            .into_any_element()
    }
}

fn render_fila_database(
    store: Entity<AppStore>,
    idx: usize,
    entrada: EntradaBaseDatos,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let nombre = entrada.nombre.clone();
    let meta = match (entrada.tamano, entrada.gestionada) {
        (Some(bytes), true) => formatear_tamano(bytes),
        (Some(bytes), false) => format!("{} · Ubicación externa", formatear_tamano(bytes)),
        (None, true) => "Archivo SQLite".into(),
        (None, false) => "Ubicación externa".into(),
    };

    let ruta_activar = entrada.ruta.clone();
    let nombre_activar = nombre.clone();
    let store_activar = store.clone();

    let ruta_respaldar = entrada.ruta.clone();
    let store_respaldar = store.clone();

    let ruta_renombrar = entrada.ruta.clone();
    let store_renombrar = store.clone();

    let ruta_eliminar = entrada.ruta.clone();
    let nombre_eliminar = nombre.clone();
    let store_eliminar = store;

    h_flex()
        .id(("cfg-db-row", idx))
        .w_full()
        .min_w_0()
        .items_center()
        .justify_between()
        .gap_3()
        .py_2()
        .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .when(entrada.activa, |el| el.font_semibold())
                                .when(!entrada.activa, |el| el.font_medium())
                                .text_color(theme.foreground)
                                .child(nombre),
                        )
                        .when(entrada.activa, |el| {
                            el.child(Tag::success().child("Activa"))
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(meta),
                ),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap_1()
                .when(!entrada.activa, |el| {
                    el.child(
                        Button::new(("cfg-activar-db", idx))
                            .outline()
                            .small()
                            .icon(IconName::Check)
                            .etiqueta("Activar")
                            .tooltip("Usar esta base de datos")
                            .on_click(move |_, window, cx| {
                                let res = store_activar.update(cx, |s, cx| {
                                    s.cambiar_base_datos(ruta_activar.clone(), cx)
                                });
                                match res {
                                    Ok(()) => window.push_notification(
                                        Notification::success(format!(
                                            "Base de datos '{nombre_activar}' activada."
                                        )),
                                        cx,
                                    ),
                                    Err(err) => {
                                        window.push_notification(Notification::error(err), cx);
                                    }
                                }
                            }),
                    )
                })
                .child(
                    Button::new(("cfg-respaldar-db", idx))
                        .ghost()
                        .small()
                        .icon(IconName::DatabaseBackup)
                        .tooltip("Respaldar")
                        .on_click(move |_, window, cx| {
                            abrir_dialog_respaldar_db(
                                store_respaldar.clone(),
                                ruta_respaldar.clone(),
                                window,
                                cx,
                            );
                        }),
                )
                .when(entrada.gestionada, |el| {
                    el.child(
                        Button::new(("cfg-renombrar-db", idx))
                            .ghost()
                            .small()
                            .icon(IconName::Pencil)
                            .tooltip("Renombrar")
                            .on_click(move |_, window, cx| {
                                abrir_dialog_renombrar_db(
                                    store_renombrar.clone(),
                                    ruta_renombrar.clone(),
                                    window,
                                    cx,
                                );
                            }),
                    )
                })
                .when(entrada.gestionada, |el| {
                    let boton = Button::new(("cfg-eliminar-db", idx))
                        .ghost()
                        .small()
                        .icon(IconName::Trash);
                    if entrada.activa {
                        el.child(
                            boton
                                .disabled(true)
                                .tooltip("No se puede eliminar la base de datos activa"),
                        )
                    } else {
                        el.child(boton.tooltip("Eliminar").on_click(move |_, window, cx| {
                            abrir_dialog_eliminar_db(
                                store_eliminar.clone(),
                                ruta_eliminar.clone(),
                                nombre_eliminar.clone(),
                                window,
                                cx,
                            );
                        }))
                    }
                }),
        )
}

struct CrearBaseDatosView {
    store: Entity<AppStore>,
    nombre_input: Entity<InputState>,
    error: Option<String>,
    _subscription: Subscription,
}

impl CrearBaseDatosView {
    fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nombre_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Ej.: personal o negocio"));
        let subscription = cx.subscribe_in(
            &nombre_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => {
                    this.crear(window, cx);
                }
                _ => {}
            },
        );
        Self {
            store,
            nombre_input,
            error: None,
            _subscription: subscription,
        }
    }

    fn crear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let nombre = self.nombre_input.read(cx).value().to_string();
        let resultado = self
            .store
            .update(cx, |s, cx| s.crear_base_datos(&nombre, cx));
        match resultado {
            Ok(ruta) => {
                let archivo = nombre_archivo(&ruta);
                self.error = None;
                self.nombre_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                window.push_notification(
                    Notification::success(format!("Base de datos '{archivo}' creada y activada.")),
                    cx,
                );
                cx.notify();
            }
            Err(err) => {
                self.error = Some(err);
                cx.notify();
            }
        }
    }
}

impl Render for CrearBaseDatosView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Entrada::new(&self.nombre_input)),
                    )
                    .child(
                        Button::new("cfg-crear-db")
                            .primary()
                            .icon(IconName::Plus)
                            .etiqueta("Crear")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.crear(window, cx);
                            })),
                    ),
            )
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

struct RenombrarDbForm {
    store: Entity<AppStore>,
    origen: PathBuf,
    es_activa: bool,
    nombre_input: Entity<InputState>,
    error: Option<String>,
}

impl RenombrarDbForm {
    fn new(
        store: Entity<AppStore>,
        origen: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let es_activa = store.read(cx).es_base_datos_activa(&origen);
        let stem = origen
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();
        let nombre_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Nuevo nombre")
                .default_value(stem)
        });
        Self {
            store,
            origen,
            es_activa,
            nombre_input,
            error: None,
        }
    }
}

impl FormularioDialog for RenombrarDbForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let nuevo = self.nombre_input.read(cx).value().to_string();
        let destino = self
            .store
            .update(cx, |s, cx| s.renombrar_base_datos(&self.origen, &nuevo, cx))?;
        let archivo = nombre_archivo(&destino);
        Ok(format!("Base de datos renombrada a '{archivo}'."))
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for RenombrarDbForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let actual = nombre_archivo(&self.origen);
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!("Archivo actual: {actual}")),
            )
            .child(form_field(
                "Nuevo nombre",
                Entrada::new(&self.nombre_input),
                cx,
            ))
            .when(self.es_activa, |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("La base de datos activa seguirá abierta con el nuevo nombre."),
                )
            })
            .when_some(self.error.clone(), |el, err| {
                el.child(error_banner(err, cx))
            })
    }
}

fn abrir_dialog_renombrar_db(
    store: Entity<AppStore>,
    origen: PathBuf,
    window: &mut Window,
    cx: &mut App,
) {
    abrir_dialog_formulario(
        "Renombrar base de datos",
        ANCHO_COMPACTO,
        ALTO_COMPACTO,
        "Renombrar",
        move |window, cx| cx.new(|cx| RenombrarDbForm::new(store, origen, window, cx)),
        window,
        cx,
    );
}

struct RespaldarDbForm {
    store: Entity<AppStore>,
    origen: PathBuf,
    nombre_input: Entity<InputState>,
    error: Option<String>,
}

impl RespaldarDbForm {
    fn new(
        store: Entity<AppStore>,
        origen: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hoy = Local::now().format("%Y-%m-%d").to_string();
        let sugerido = store
            .read(cx)
            .directorio()
            .nombre_respaldo_sugerido(&origen, &hoy);
        let nombre_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Nombre del respaldo")
                .default_value(sugerido)
        });
        Self {
            store,
            origen,
            nombre_input,
            error: None,
        }
    }
}

impl FormularioDialog for RespaldarDbForm {
    fn guardar(&mut self, cx: &mut Context<Self>) -> Result<String, String> {
        let nombre = self.nombre_input.read(cx).value().to_string();
        let destino = self.store.update(cx, |s, cx| {
            s.respaldar_base_datos(&self.origen, &nombre, cx)
        })?;
        let archivo = nombre_archivo(&destino);
        Ok(format!("Respaldo '{archivo}' creado correctamente."))
    }

    fn establecer_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }
}

impl Render for RespaldarDbForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let origen = nombre_archivo(&self.origen);
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!("Origen: {origen}")),
            )
            .child(form_field(
                "Nombre del respaldo",
                Entrada::new(&self.nombre_input),
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(
                        "Se creará una copia independiente en la carpeta de bases de datos. Podrás activarla cuando la necesites.",
                    ),
            )
            .when_some(self.error.clone(), |el, err| el.child(error_banner(err, cx)))
    }
}

fn abrir_dialog_respaldar_db(
    store: Entity<AppStore>,
    origen: PathBuf,
    window: &mut Window,
    cx: &mut App,
) {
    abrir_dialog_formulario(
        "Respaldar base de datos",
        ANCHO_COMPACTO,
        ALTO_COMPACTO,
        "Crear respaldo",
        move |window, cx| cx.new(|cx| RespaldarDbForm::new(store, origen, window, cx)),
        window,
        cx,
    );
}

fn abrir_dialog_eliminar_db(
    store: Entity<AppStore>,
    ruta: PathBuf,
    nombre: String,
    window: &mut Window,
    cx: &mut App,
) {
    let mensaje = format!(
        "¿Seguro que deseas eliminar la base de datos '{nombre}'? Se borrarán permanentemente todas sus cuentas, movimientos, categorías y monedas. Esta acción no se puede deshacer."
    );
    abrir_dialog_confirmar(
        "Eliminar base de datos",
        mensaje,
        "Eliminar",
        move |cx| {
            store
                .update(cx, |s, cx| s.eliminar_base_datos(&ruta, cx))
                .map(|()| format!("Base de datos '{nombre}' eliminada."))
        },
        window,
        cx,
    );
}

fn nombre_archivo(ruta: &Path) -> String {
    ruta.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| ruta.to_string_lossy().into_owned())
}

fn formatear_tamano(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{} KB", (bytes + KB / 2) / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gfp_config::{Configuracion, DirectorioApp};
    use gpui_kit::{AppContext, TestAppContext};
    use tempfile::tempdir;

    use super::{
        CrearBaseDatosView, ListaBasesDatosView, RenombrarDbForm, RespaldarDbForm,
        formatear_tamano, nombre_archivo,
    };
    use crate::components::dialogs::FormularioDialog;
    use crate::store::AppStore;
    use crate::test_support::{abrir_store_en_disco, abrir_ventana_prueba};

    #[test]
    fn formatear_tamano_y_nombre_archivo_cubren_unidades_y_rutas() {
        assert_eq!(formatear_tamano(0), "0 B");
        assert_eq!(formatear_tamano(1023), "1023 B");
        assert_eq!(formatear_tamano(1024), "1 KB");
        assert_eq!(formatear_tamano(1536), "2 KB");
        assert_eq!(formatear_tamano(1024 * 1024), "1.0 MB");
        assert_eq!(formatear_tamano(2_621_440), "2.5 MB");

        assert_eq!(nombre_archivo(Path::new("/tmp/gfp/negocio.db")), "negocio.db");
        assert_eq!(nombre_archivo(Path::new(":memory:")), ":memory:");
        assert_eq!(nombre_archivo(Path::new("solo.db")), "solo.db");
    }

    #[gpui_kit::test]
    fn lista_bases_datos_distingue_activa_gestionada_y_externa(cx: &mut TestAppContext) {
        let (_tmp, _dir, store) = abrir_store_en_disco(cx);
        store.update(cx, |s, cx| {
            s.crear_base_datos("negocio", cx).unwrap();
        });

        let lista = cx.new(|cx| ListaBasesDatosView::new(store.clone(), cx));
        let entradas = lista.read_with(cx, |v, cx| v.entradas(cx).unwrap());
        assert_eq!(entradas.len(), 2);
        assert!(entradas.iter().all(|e| e.gestionada));
        let activa = entradas.iter().find(|e| e.activa).unwrap();
        assert_eq!(activa.nombre, "negocio.db");
        assert!(activa.tamano.is_some());

        // Con una base externa fuera de `carpeta_databases`, aparece primero marcada como no gestionada.
        let tmp_ext = tempdir().unwrap();
        let dir_ext = DirectorioApp::desde_raiz(tmp_ext.path().join("app")).unwrap();
        let ruta_ext = tmp_ext.path().join("externa.db");
        let store_ext = AppStore::abrir(
            dir_ext,
            Configuracion::default(),
            ruta_ext.to_str().unwrap(),
        )
        .unwrap();
        let store_ext = cx.new(|_| store_ext);
        let lista_ext = cx.new(|cx| ListaBasesDatosView::new(store_ext, cx));
        let entradas_ext = lista_ext.read_with(cx, |v, cx| v.entradas(cx).unwrap());
        assert_eq!(entradas_ext.len(), 1);
        assert_eq!(entradas_ext[0].nombre, "externa.db");
        assert!(entradas_ext[0].activa);
        assert!(!entradas_ext[0].gestionada);
    }

    #[gpui_kit::test]
    fn formularios_crear_renombrar_y_respaldar_db_actualizan_store_y_reportan_errores(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let cx = abrir_ventana_prueba(cx);

        // 1. CrearBaseDatosView valida nombre vacío/duplicado y al crear limpia input y error.
        let ruta_proyecto = cx.update(|window, cx| {
            let crear = cx.new(|cx| CrearBaseDatosView::new(store.clone(), window, cx));
            crear.update(cx, |v, cx| {
                v.crear(window, cx);
                assert!(v.error.is_some());

                v.nombre_input
                    .update(cx, |i, cx| i.replace_all("proyecto", window, cx));
                v.crear(window, cx);
                assert!(v.error.is_none());
                assert!(v.nombre_input.read(cx).value().is_empty());
            });
            dir.ruta_database("proyecto")
        });
        assert!(store.read_with(cx, |s, _| s.es_base_datos_activa(&ruta_proyecto)));

        // 2. RenombrarDbForm prellena el stem, detecta es_activa, rechaza duplicado y renombra.
        let ruta_empresa = cx.update(|window, cx| {
            let form = cx.new(|cx| {
                RenombrarDbForm::new(store.clone(), ruta_proyecto.clone(), window, cx)
            });
            form.update(cx, |f, cx| {
                assert!(f.es_activa);
                assert_eq!(f.nombre_input.read(cx).value(), "proyecto");

                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("principal", window, cx));
                assert!(f.guardar(cx).is_err());

                f.nombre_input
                    .update(cx, |i, cx| i.replace_all("empresa", window, cx));
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("empresa.db"));
            });
            dir.ruta_database("empresa")
        });
        assert!(store.read_with(cx, |s, _| s.es_base_datos_activa(&ruta_empresa)));

        // 3. RespaldarDbForm sugiere nombre con el origen y crea copia sin cambiar la activa.
        cx.update(|window, cx| {
            let form = cx.new(|cx| {
                RespaldarDbForm::new(store.clone(), ruta_empresa.clone(), window, cx)
            });
            form.update(cx, |f, cx| {
                assert!(f.nombre_input.read(cx).value().contains("empresa"));
                let msg = f.guardar(cx).unwrap();
                assert!(msg.contains("Respaldo"));
            });
        });
        assert!(store.read_with(cx, |s, _| s.es_base_datos_activa(&ruta_empresa)));
        assert_eq!(dir.listar_databases().unwrap().len(), 3);
    }
}
