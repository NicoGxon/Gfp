use gfp_config::FormatoNumero;
use gpui_kit::component::input::{InputEditsEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Window};

use crate::format::agrupar;

pub fn campo_monto<T: 'static>(
    inicial: String,
    formato: FormatoNumero,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Entity<InputState> {
    let campo = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(formato.etiqueta())
            .default_value(inicial)
    });
    let mut agrupacion_invalida = false;
    cx.subscribe_in(
        &campo,
        window,
        move |_, campo, evento: &InputEditsEvent, window, cx| {
            let Some((cambio, texto)) = evento.edits().last() else {
                return;
            };
            let actual = texto.to_string();
            let estado = campo.read(cx);
            if estado.value().as_str() != actual {
                return;
            }
            let Some(insertado) = actual.get(cambio.start_byte..cambio.new_end_byte) else {
                return;
            };
            let (miles, decimal) = formato.separadores();
            // Una agrupación escrita a mano que está incompleta (p. ej. «125.»)
            // no debe pasar a «1.255» cuando el usuario escribe «125.5».
            if agrupacion_invalida || insertado.contains(miles) {
                let entero = actual
                    .trim_start_matches('-')
                    .split(decimal)
                    .next()
                    .unwrap_or_default();
                agrupacion_invalida =
                    entero.contains(miles) && agrupar(&entero.replace(miles, ""), miles) != entero;
                if agrupacion_invalida {
                    return;
                }
            }
            if let Some((salida, cursor)) = reagrupar(&actual, estado.cursor(), insertado, formato)
            {
                campo.update(cx, |estado, cx| {
                    estado.replace_all(salida, window, cx);
                    estado.set_selections(vec![(cursor..cursor, false)], cx);
                });
            }
        },
    )
    .detach();
    campo
}

/// Solo reposiciona los separadores existentes. Si se pega un importe con
/// separadores propios, el parser debe validarlos sin reinterpretar el valor.
fn reagrupar(
    texto: &str,
    cursor: usize,
    insertado: &str,
    formato: FormatoNumero,
) -> Option<(String, usize)> {
    let (miles, decimal) = formato.separadores();
    if insertado.contains(miles) || !texto.is_ascii() {
        return None;
    }
    let numero = texto.strip_prefix('-').unwrap_or(texto);
    let signo = &texto[..texto.len() - numero.len()];
    let (entero, resto) = numero.split_at(numero.find(decimal).unwrap_or(numero.len()));
    let digitos = entero.replace(miles, "");
    if !digitos.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let salida = format!("{signo}{}{resto}", agrupar(&digitos, miles));
    if salida == texto {
        return None;
    }
    // Contar caracteres significativos a la izquierda del cursor, no bytes añadidos.
    let n = texto.get(..cursor)?.chars().filter(|&c| c != miles).count();
    let posicion = salida
        .char_indices()
        .filter(|&(_, c)| c != miles)
        .take(n)
        .last()
        .map_or(0, |(i, _)| i + 1);
    Some((salida, posicion))
}

#[cfg(test)]
mod tests {
    use super::*;
    use FormatoNumero::{ComaDecimal, PuntoDecimal};

    #[test]
    fn agrupa_sin_mover_el_cursor_al_final() {
        assert_eq!(
            reagrupar("10000000", 8, "10000000", ComaDecimal),
            Some(("10.000.000".into(), 10))
        );
        assert_eq!(
            reagrupar("-1.2345,60", 4, "2", ComaDecimal),
            Some(("-12.345,60".into(), 3))
        );
        assert_eq!(
            reagrupar("1,23.50", 4, "", PuntoDecimal),
            Some(("123.50".into(), 3))
        );
        assert_eq!(reagrupar("125.50", 6, "125.50", ComaDecimal), None);
        assert_eq!(
            reagrupar("1000,", 5, "1000,", ComaDecimal),
            Some(("1.000,".into(), 6))
        );
    }
}
