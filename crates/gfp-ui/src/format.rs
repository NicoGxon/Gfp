use gfp_dominio::entidades::{
    ClasificacionTransaccion, DireccionFlujo, EstadoTransaccion, Moneda, TipoCuenta,
};

pub fn formatear_dinero(monto: i64, moneda: &Moneda) -> String {
    let signo = if monto < 0 { "-" } else { "" };
    let abs = monto.unsigned_abs();

    if moneda.decimales == 0 {
        return format!(
            "{}{} {}",
            signo,
            formatear_entero_con_miles(abs),
            moneda.codigo
        );
    }

    let factor = 10_u64.pow(moneda.decimales as u32);
    let entera = abs / factor;
    let frac = abs % factor;
    format!(
        "{}{}.{:0width$} {}",
        signo,
        formatear_entero_con_miles(entera),
        frac,
        moneda.codigo,
        width = moneda.decimales as usize
    )
}

/// Formatea un monto en unidades mínimas sin separadores ni símbolo, listo para editar en un `Input`.
pub fn formatear_monto_editable(monto: i64, decimales: u8) -> String {
    let signo = if monto < 0 { "-" } else { "" };
    let abs = monto.unsigned_abs();
    if decimales == 0 {
        return format!("{}{}", signo, abs);
    }
    let factor = 10_u64.pow(decimales as u32);
    let entera = abs / factor;
    let frac = abs % factor;
    format!(
        "{}{}.{:0width$}",
        signo,
        entera,
        frac,
        width = decimales as usize
    )
}

fn formatear_entero_con_miles(valor: u64) -> String {
    let digitos = valor.to_string();
    let len = digitos.len();
    let mut salida = String::with_capacity(len + len / 3);
    for (idx, ch) in digitos.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            salida.push(',');
        }
        salida.push(ch);
    }
    salida
}

pub fn parsear_monto(
    texto: &str,
    decimales: u8,
    permitir_negativo: bool,
) -> Result<i64, &'static str> {
    let limpio = texto.trim();
    if limpio.is_empty() {
        return Err("el monto está vacío");
    }

    let (negativo, resto) = match limpio.strip_prefix('-') {
        Some(r) => {
            if !permitir_negativo {
                return Err("no se permiten valores negativos");
            }
            (true, r)
        }
        None => (false, limpio),
    };

    let mut partes = resto.split('.');
    let entera_str = partes.next().unwrap_or("");
    let frac_str = partes.next();
    if partes.next().is_some() {
        return Err("formato decimal inválido");
    }

    let entera: i64 = entera_str.parse().map_err(|_| "parte entera inválida")?;
    if entera < 0 {
        return Err("signo inválido");
    }

    let factor = 10_i64
        .checked_pow(decimales as u32)
        .ok_or("demasiados decimales")?;

    let fraccion: i64 = match frac_str {
        None => 0,
        Some(_) if decimales == 0 => return Err("esta moneda no admite decimales"),
        Some(f) => {
            if f.len() > decimales as usize {
                return Err("excede los decimales de la moneda");
            }
            if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
                return Err("parte decimal inválida");
            }
            let padded = format!("{:0<width$}", f, width = decimales as usize);
            padded.parse().map_err(|_| "parte decimal inválida")?
        }
    };

    let total = entera
        .checked_mul(factor)
        .and_then(|v| v.checked_add(fraccion))
        .ok_or("desbordamiento numérico")?;

    Ok(if negativo { -total } else { total })
}

pub fn etiqueta_tipo_cuenta(tipo: &TipoCuenta) -> &'static str {
    match tipo {
        TipoCuenta::Efectivo => "Efectivo",
        TipoCuenta::Banco => "Banco",
        TipoCuenta::TarjetaCredito => "Tarjeta de crédito",
        TipoCuenta::Inversion => "Inversión",
    }
}

pub fn etiqueta_clasificacion(clasificacion: &ClasificacionTransaccion) -> &'static str {
    match clasificacion {
        ClasificacionTransaccion::Ingreso => "Ingreso",
        ClasificacionTransaccion::Gasto => "Gasto",
        ClasificacionTransaccion::Transferencia => "Transferencia",
    }
}

pub fn etiqueta_flujo(flujo: &DireccionFlujo) -> &'static str {
    match flujo {
        DireccionFlujo::Entrada => "Entrada",
        DireccionFlujo::Salida => "Salida",
    }
}

pub fn etiqueta_estado(estado: &EstadoTransaccion) -> &'static str {
    match estado {
        EstadoTransaccion::Completado => "Completado",
        EstadoTransaccion::Pendiente => "Pendiente",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatea_dinero_con_y_sin_decimales() {
        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        let cop = Moneda {
            codigo: "COP".into(),
            decimales: 0,
        };

        assert_eq!(formatear_dinero(125_050, &usd), "1,250.50 USD");
        assert_eq!(formatear_dinero(-500, &usd), "-5.00 USD");
        assert_eq!(formatear_dinero(1_500_000, &cop), "1,500,000 COP");
    }

    #[test]
    fn parsea_montos_validos_e_invalidos() {
        assert_eq!(parsear_monto("125.5", 2, false), Ok(12_550));
        assert_eq!(parsear_monto("-10.25", 2, true), Ok(-1_025));
        assert!(parsear_monto("-10", 2, false).is_err());
        assert!(parsear_monto("10.5", 0, false).is_err());
    }
}
