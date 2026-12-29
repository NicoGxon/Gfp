use chrono::NaiveDate;
use gfp_config::FormatoFecha;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::calendar::{Calendar, CalendarEvent, CalendarState, Date};
use gpui_kit::component::input::InputState;
use gpui_kit::component::popover::Popover;
use gpui_kit::*;

use crate::components::Entrada;
use crate::components::escala::{limite_en_viewport, rem_seguro};

fn interpretar(texto: &str, formato: FormatoFecha) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(texto.trim(), formato.patron())
        .map_err(|_| format!("Fecha inválida. Usa {}.", formato.etiqueta()))
}

/// El texto es la fuente de verdad: abrir y cerrar el calendario no corrige
/// ni sustituye una fecha que el usuario aún está escribiendo.
pub struct CampoFecha {
    entrada: Entity<InputState>,
    calendario: Entity<CalendarState>,
    formato: FormatoFecha,
    abierto: bool,
}

impl CampoFecha {
    pub fn new(
        inicial: NaiveDate,
        formato: FormatoFecha,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entrada = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(formato.etiqueta())
                .default_value(inicial.format(formato.patron()).to_string())
        });
        let calendario = cx.new(|cx| CalendarState::new(window, cx));
        cx.subscribe_in(
            &calendario,
            window,
            |this, _, evento: &CalendarEvent, window, cx| {
                let CalendarEvent::Selected(fecha) = evento;
                if let Some(texto) = fecha.format(this.formato.patron()) {
                    this.entrada
                        .update(cx, |input, cx| input.set_value(texto, window, cx));
                    this.abierto = false;
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            entrada,
            calendario,
            formato,
            abierto: false,
        }
    }

    pub fn valor(&self, cx: &App) -> Result<NaiveDate, String> {
        interpretar(&self.entrada.read(cx).value(), self.formato)
    }

    #[cfg(test)]
    pub(crate) fn establecer_texto_prueba(
        &mut self,
        texto: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.entrada
            .update(cx, |input, cx| input.replace_all(texto, window, cx));
    }
}

impl Render for CampoFecha {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let calendario = self.calendario.clone();
        let selector = Popover::new("fecha-calendario")
            .open(self.abierto)
            .on_open_change(cx.listener(|this, abierto: &bool, window, cx| {
                this.abierto = *abierto;
                if *abierto {
                    let actual = this
                        .valor(cx)
                        .ok()
                        .and_then(|d| d.to_string().parse::<jiff::civil::Date>().ok());
                    this.calendario
                        .update(cx, |cal, cx| cal.set_date(Date::Single(actual), window, cx));
                }
                cx.notify();
            }))
            .trigger(
                Button::new("elegir-fecha")
                    .ghost()
                    .icon(IconName::Calendar)
                    .tooltip("Elegir fecha"),
            )
            .content(move |_, window, _| {
                let rem = rem_seguro(window.rem_size());
                let disponible = (window.viewport_size().width - px(32.)).max(px(0.));
                let limite = limite_en_viewport(disponible, 1.0, px(220.)).max(px(1.));
                let ancho = rems(16.).to_pixels(rem).min(limite);
                Calendar::new(&calendario)
                    .border_0()
                    .rounded_none()
                    .p_0()
                    .w(ancho)
            });
        Entrada::new(&self.entrada).suffix(selector)
    }
}

#[cfg(test)]
mod tests {
    use super::{FormatoFecha, NaiveDate, interpretar};
    #[test]
    fn entrada_manual_y_calendario_comparten_formato() {
        let fecha = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        for (formato, texto) in [
            (FormatoFecha::Iso, "2024-02-29"),
            (FormatoFecha::Latam, "29/02/2024"),
            (FormatoFecha::Usa, "02/29/2024"),
        ] {
            let dia: jiff::civil::Date = fecha.to_string().parse().unwrap();
            assert_eq!(dia.strftime(formato.patron()).to_string(), texto);
            assert_eq!(interpretar(texto, formato), Ok(fecha));
        }
        assert!(interpretar("29/02/2025", FormatoFecha::Latam).is_err());
        assert!(interpretar("", FormatoFecha::Iso).is_err());
    }
}
