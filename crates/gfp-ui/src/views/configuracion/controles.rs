use gfp_config::{OpacidadVentana, TamanoFuente};
use gpui_kit::component::input::{InputEvent, InputState, NumberInput};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme, Sizable, h_flex};
use gpui_kit::*;

use crate::store::{AppStore, AppStoreEvent};

use super::sesion::{aplicar_preferencia_en_ventana, previsualizar_apariencia_en_ventana};

pub(super) struct ControlOpacidad {
    store: Entity<AppStore>,
    slider: Entity<SliderState>,
    valor_visible: OpacidadVentana,
    ultimo_guardado: OpacidadVentana,
    _subscriptions: [Subscription; 2],
}

impl ControlOpacidad {
    pub(super) fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
                    if let Some(opacidad) = OpacidadVentana::desde_f32(valor.start()) {
                        this.previsualizar(opacidad, window, cx);
                    }
                }
                SliderEvent::Release(valor) => {
                    let opacidad =
                        OpacidadVentana::desde_f32(valor.start()).unwrap_or(this.valor_visible);
                    this.persistir(opacidad, window, cx);
                }
            },
        );
        let sub_store = cx.subscribe_in(
            &store,
            window,
            |this, _, _: &AppStoreEvent, window, cx| {
                this.sincronizar_desde_store(window, cx);
            },
        );

        Self {
            store,
            slider,
            valor_visible: actual,
            ultimo_guardado: actual,
            _subscriptions: [sub_slider, sub_store],
        }
    }

    pub(super) fn valor_visible(&self) -> OpacidadVentana {
        self.valor_visible
    }

    pub(super) fn restablecer(
        &mut self,
        objetivo: OpacidadVentana,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let actual = self.store.read(cx).configuracion().apariencia.opacidad;
        if actual != objetivo {
            self.persistir(objetivo, window, cx);
        } else if self.valor_visible != objetivo {
            self.valor_visible = objetivo;
            let persistida = self.store.read(cx).configuracion().apariencia.clone();
            previsualizar_apariencia_en_ventana(&persistida, window, cx);
        }
        self.slider.update(cx, |slider, cx| {
            slider.set_value(f32::from(self.valor_visible.valor()), window, cx);
        });
        cx.notify();
    }

    fn sincronizar_desde_store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self.store.read(cx).configuracion().apariencia.opacidad;
        if actual != self.ultimo_guardado {
            self.ultimo_guardado = actual;
            self.valor_visible = actual;
            self.slider.update(cx, |slider, cx| {
                slider.set_value(f32::from(actual.valor()), window, cx);
            });
        }
        cx.notify();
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
        previsualizar_apariencia_en_ventana(&vista_previa, window, cx);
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
            previsualizar_apariencia_en_ventana(&persistida, window, cx);
            self.slider.update(cx, |slider, cx| {
                slider.set_value(f32::from(persistida.opacidad.valor()), window, cx);
            });
        }
        cx.notify();
    }

    pub(super) fn confirmar_pendiente(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self.store.read(cx).configuracion().apariencia.opacidad;
        if self.valor_visible != actual {
            self.persistir(self.valor_visible, window, cx);
        }
    }
}

impl Render for ControlOpacidad {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .debug_selector(|| "cfg-opacidad-control".into())
            .w(rems(13.5))
            .items_center()
            .gap_3()
            .child(
                div().flex_1().min_w_0().child(
                    Slider::new(&self.slider).accessibility_label("Opacidad de la ventana"),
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

pub(super) struct ControlTamanoFuente {
    store: Entity<AppStore>,
    input: Entity<InputState>,
    ultimo_valor: TamanoFuente,
    _subscriptions: [Subscription; 2],
}

impl ControlTamanoFuente {
    pub(super) fn new(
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
        let sub_store = cx.subscribe_in(
            &store,
            window,
            |this, _, _: &AppStoreEvent, window, cx| {
                this.sincronizar_desde_store(window, cx);
            },
        );

        Self {
            store,
            input,
            ultimo_valor: actual,
            _subscriptions: [sub_input, sub_store],
        }
    }

    fn sincronizar_desde_store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self.store.read(cx).configuracion().apariencia.tamano_fuente;
        if actual != self.ultimo_valor {
            self.ultimo_valor = actual;
            self.input.update(cx, |input, cx| {
                input.set_value(actual.valor().to_string(), window, cx);
            });
        }
        cx.notify();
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

    pub(super) fn confirmar_entrada(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
    use std::fs;

    use gfp_config::{Configuracion, OpacidadVentana, TamanoFuente};
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{AppContext, TestAppContext, px};

    use super::{ControlOpacidad, ControlTamanoFuente};
    use crate::apariencia::{es_ventana_translucida, inicializar};
    use crate::test_support::{abrir_store_en_disco, abrir_ventana_prueba};

    #[gpui_kit::test]
    fn control_opacidad_previsualiza_confirma_pendiente_restablece_y_revierte_ante_error(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let apariencia_inicial = store.read_with(cx, |s, _| s.configuracion().apariencia.clone());
        let cx = abrir_ventana_prueba(cx);
        cx.update(|_, cx| inicializar(&dir, &apariencia_inicial, cx));

        let control = cx.update(|window, cx| {
            cx.new(|cx| ControlOpacidad::new(store.clone(), window, cx))
        });

        // 1. Previsualizar actualiza el valor visible y la translucidez sin persistir aún.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.previsualizar(OpacidadVentana::nuevo(80), window, cx);
            });
        });
        assert_eq!(
            control.read_with(cx, |c, _| c.valor_visible()),
            OpacidadVentana::nuevo(80)
        );
        cx.read(|cx| assert!(es_ventana_translucida(cx)));
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.opacidad),
            OpacidadVentana::nuevo(100)
        );

        // 2. Confirmar pendiente persiste en store y en config.toml.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| c.confirmar_pendiente(window, cx));
        });
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.opacidad),
            OpacidadVentana::nuevo(80)
        );
        assert_eq!(
            Configuracion::cargar(&dir).unwrap().apariencia.opacidad,
            OpacidadVentana::nuevo(80)
        );

        // 3. Restablecer vuelve al objetivo (100%) en memoria, tema y disco.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.restablecer(OpacidadVentana::nuevo(100), window, cx);
            });
        });
        assert_eq!(
            control.read_with(cx, |c, _| c.valor_visible()),
            OpacidadVentana::nuevo(100)
        );
        cx.read(|cx| assert!(!es_ventana_translucida(cx)));

        // 4. Si falla persistir en config.toml, revierte valor visible y apariencia al valor guardado.
        fs::write(dir.archivo_config(), "[corrupto").unwrap();
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.persistir(OpacidadVentana::nuevo(70), window, cx);
            });
        });
        assert_eq!(
            control.read_with(cx, |c, _| c.valor_visible()),
            OpacidadVentana::nuevo(100)
        );
        cx.read(|cx| assert!(!es_ventana_translucida(cx)));
    }

    #[gpui_kit::test]
    fn control_tamano_fuente_aplica_en_vivo_acota_al_confirmar_y_sincroniza_desde_store(
        cx: &mut TestAppContext,
    ) {
        let (_tmp, dir, store) = abrir_store_en_disco(cx);
        let apariencia_inicial = store.read_with(cx, |s, _| s.configuracion().apariencia.clone());
        let cx = abrir_ventana_prueba(cx);
        cx.update(|_, cx| inicializar(&dir, &apariencia_inicial, cx));

        let control = cx.update(|window, cx| {
            cx.new(|cx| ControlTamanoFuente::new(store.clone(), window, cx))
        });

        // 1. Dígito parcial ("2") en vivo no provoca salto inmediato al mínimo.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.input.update(cx, |i, cx| i.replace_all("2", window, cx));
                c.aplicar_si_valido(window, cx);
            });
        });
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.tamano_fuente),
            TamanoFuente::nuevo(16)
        );

        // 2. Valor válido en vivo ("20") aplica inmediatamente a store y tema.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.input.update(cx, |i, cx| i.replace_all("20", window, cx));
                c.aplicar_si_valido(window, cx);
            });
        });
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.tamano_fuente),
            TamanoFuente::nuevo(20)
        );
        cx.read(|cx| assert_eq!(Theme::global(cx).font_size, px(20.)));

        // 3. Valor fuera de rango ("99") al confirmar se acota a MAX (28) y normaliza el texto.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.input.update(cx, |i, cx| i.replace_all("99", window, cx));
                c.confirmar_entrada(window, cx);
            });
        });
        let max = TamanoFuente::MAX;
        assert_eq!(
            store.read_with(cx, |s, _| s.configuracion().apariencia.tamano_fuente),
            TamanoFuente::nuevo(max)
        );
        assert_eq!(
            control.read_with(cx, |c, cx| c.input.read(cx).value().to_string()),
            max.to_string()
        );

        // 4. Texto no numérico al confirmar restaura el último valor persistido.
        cx.update(|window, cx| {
            control.update(cx, |c, cx| {
                c.input.update(cx, |i, cx| i.replace_all("abc", window, cx));
                c.confirmar_entrada(window, cx);
            });
        });
        assert_eq!(
            control.read_with(cx, |c, cx| c.input.read(cx).value().to_string()),
            max.to_string()
        );

        // 5. Cambio externo en AppStore sincroniza el input automáticamente.
        store.update(cx, |s, cx| {
            s.actualizar_preferencias(
                |cfg| cfg.apariencia.tamano_fuente = TamanoFuente::nuevo(14),
                cx,
            )
            .unwrap();
        });
        cx.run_until_parked();
        assert_eq!(
            control.read_with(cx, |c, cx| c.input.read(cx).value().to_string()),
            "14"
        );
    }
}
