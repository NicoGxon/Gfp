use chrono::Local;
use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{
    ClasificacionTransaccion, DireccionFlujo, EstadoEjecucionPresupuesto, EstadoTransaccion,
    Moneda, Movimiento, NaiveDate, PeriodoMensual, ProgresoDeuda, TipoCuenta,
    TotalesFlujoPresupuesto,
};

pub fn formatear_dinero(monto: i64, moneda: &Moneda, formato: FormatoNumero) -> String {
    format!(
        "{} {}",
        formatear_monto_editable(monto, moneda.decimales, formato),
        moneda.codigo
    )
}

pub fn formatear_dinero_absoluto(monto: i64, moneda: &Moneda, formato: FormatoNumero) -> String {
    format!(
        "{} {}",
        formatear_magnitud(monto.unsigned_abs(), moneda.decimales, formato),
        moneda.codigo
    )
}

pub fn formatear_monto_editable(monto: i64, decimales: u8, formato: FormatoNumero) -> String {
    let signo = if monto < 0 { "-" } else { "" };
    format!(
        "{signo}{}",
        formatear_magnitud(monto.unsigned_abs(), decimales, formato)
    )
}

fn formatear_magnitud(magnitud: u64, decimales: u8, formato: FormatoNumero) -> String {
    let (miles, decimal) = formato.separadores();
    let cifras = format!("{:0width$}", magnitud, width = decimales as usize + 1);
    let (entero, fraccion) = cifras.split_at(cifras.len() - decimales as usize);
    let mut salida = agrupar(entero, miles);
    if !fraccion.is_empty() {
        salida.push(decimal);
        salida.push_str(fraccion);
    }
    salida
}

pub(crate) fn agrupar(digitos: &str, miles: char) -> String {
    let mut salida = String::with_capacity(digitos.len() + digitos.len() / 3);
    for (i, ch) in digitos.char_indices() {
        if i > 0 && (digitos.len() - i).is_multiple_of(3) {
            salida.push(miles);
        }
        salida.push(ch);
    }
    salida
}

pub fn parsear_monto(
    texto: &str,
    decimales: u8,
    permitir_negativo: bool,
    formato: FormatoNumero,
) -> Result<i64, &'static str> {
    let (miles, decimal) = formato.separadores();
    let limpio = texto.trim();
    if limpio.is_empty() {
        return Err("el monto está vacío");
    }
    let negativo = limpio.starts_with('-');
    if negativo && !permitir_negativo {
        return Err("no se permiten valores negativos");
    }
    let resto = limpio.strip_prefix('-').unwrap_or(limpio);
    let (entero, fraccion) = match resto.split_once(decimal) {
        None => (resto, ""),
        Some(_) if decimales == 0 => return Err("esta moneda no admite decimales"),
        Some((_, "")) => return Err("faltan los decimales"),
        Some(partes) => partes,
    };
    let cifras = entero.replace(miles, "");
    if cifras.is_empty() || !cifras.bytes().all(|b| b.is_ascii_digit()) {
        return Err("parte entera inválida");
    }
    if entero.contains(miles) && agrupar(&cifras, miles) != entero {
        return Err("separadores de miles incorrectos");
    }
    if !fraccion.bytes().all(|b| b.is_ascii_digit()) {
        return Err("parte decimal inválida");
    }
    if fraccion.len() > decimales as usize {
        return Err("excede los decimales de la moneda");
    }
    // Convertir a unidades mínimas sin redondeos ni aritmética de punto flotante.
    let signo = if negativo { "-" } else { "" };
    format!(
        "{signo}{cifras}{fraccion:0<width$}",
        width = decimales as usize
    )
    .parse()
    .map_err(|_| "desbordamiento numérico")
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

pub fn nombre_mes(mes: u8) -> &'static str {
    match mes {
        1 => "Enero",
        2 => "Febrero",
        3 => "Marzo",
        4 => "Abril",
        5 => "Mayo",
        6 => "Junio",
        7 => "Julio",
        8 => "Agosto",
        9 => "Septiembre",
        10 => "Octubre",
        11 => "Noviembre",
        12 => "Diciembre",
        _ => "Mes",
    }
}

pub fn formatear_periodo(periodo: PeriodoMensual) -> String {
    format!("{} {}", nombre_mes(periodo.mes()), periodo.anio())
}

pub fn fecha_actual() -> NaiveDate {
    Local::now().date_naive()
}

pub fn periodo_actual() -> PeriodoMensual {
    PeriodoMensual::desde_fecha(fecha_actual())
}

pub fn formatear_porcentaje(porcentaje: f64) -> String {
    format!("{:.0} %", porcentaje.max(0.0))
}

/// Formatea porcentajes con hasta un decimal preservando signo y separador regional.
/// A diferencia de `formatear_porcentaje`, admite negativos (tasa de ahorro y variaciones)
/// y evita redondear una variación pequeña a cero o invertir su signo.
pub fn formatear_porcentaje_decimal(
    valor: f64,
    formato: FormatoNumero,
    con_signo: bool,
) -> String {
    let (_, decimal) = formato.separadores();
    let cifra = format!("{:.1}", valor.abs());
    let cifra = cifra.strip_suffix(".0").unwrap_or(&cifra);
    let signo = if valor < 0.0 {
        "-"
    } else if con_signo && valor > 0.0 {
        "+"
    } else {
        ""
    };
    if cifra == "0" && valor != 0.0 {
        return if valor < 0.0 {
            format!("> -0{decimal}1 %")
        } else {
            format!("< 0{decimal}1 %")
        };
    }
    format!("{signo}{} %", cifra.replace('.', &decimal.to_string()))
}

/// Abrevia solo escalas gráficas de importes no negativos. El detalle y las leyendas
/// deben seguir usando `formatear_dinero` con el importe exacto.
pub fn formatear_escala_monetaria(monto: i64, decimales: u8, formato: FormatoNumero) -> String {
    let valor = monto as f64 / 10_f64.powi(i32::from(decimales));
    for (unidad, sufijo) in [(1e12, "B"), (1e9, "mil M"), (1e6, "M"), (1e3, "mil")] {
        if valor >= unidad {
            let texto = format!("{:.1}", valor / unidad);
            let cifra = texto.strip_suffix(".0").unwrap_or(&texto);
            return format!(
                "{} {sufijo}",
                cifra.replace('.', &formato.separadores().1.to_string())
            );
        }
    }
    formatear_monto_editable(monto, decimales, formato)
}

pub fn etiqueta_estado_presupuesto(
    estado: EstadoEjecucionPresupuesto,
    flujo: &DireccionFlujo,
) -> &'static str {
    match estado {
        EstadoEjecucionPresupuesto::SinPresupuesto => "Sin presupuesto",
        EstadoEjecucionPresupuesto::Excedido => "Excedido",
        EstadoEjecucionPresupuesto::Atencion => match flujo {
            DireccionFlujo::Salida => "Cerca del límite",
            DireccionFlujo::Entrada => "En progreso",
        },
        EstadoEjecucionPresupuesto::EnRango => match flujo {
            DireccionFlujo::Salida => "En rango",
            DireccionFlujo::Entrada => "Alcanzado",
        },
    }
}

pub fn formatear_diferencia_con_signo(
    monto: i64,
    moneda: &Moneda,
    formato: FormatoNumero,
) -> String {
    if monto > 0 {
        format!("+{}", formatear_dinero(monto, moneda, formato))
    } else {
        formatear_dinero(monto, moneda, formato)
    }
}

pub fn etiqueta_desviacion_flujo(
    diferencia: i64,
    flujo: &DireccionFlujo,
    moneda: &Moneda,
    formato: FormatoNumero,
) -> String {
    match flujo {
        DireccionFlujo::Salida => {
            if diferencia >= 0 {
                format!(
                    "Disponible: {}",
                    formatear_dinero(diferencia, moneda, formato)
                )
            } else {
                format!(
                    "Excedido: {}",
                    formatear_dinero_absoluto(diferencia, moneda, formato)
                )
            }
        }
        DireccionFlujo::Entrada => {
            if diferencia >= 0 {
                format!(
                    "Sobre meta: {}",
                    formatear_dinero(diferencia, moneda, formato)
                )
            } else {
                format!(
                    "Faltante: {}",
                    formatear_dinero_absoluto(diferencia, moneda, formato)
                )
            }
        }
    }
}

pub fn resumen_meta_flujo(
    totales: &TotalesFlujoPresupuesto,
    flujo: &DireccionFlujo,
    moneda: &Moneda,
    formato: FormatoNumero,
    incluir_porcentaje: bool,
) -> String {
    if totales.presupuestado <= 0 {
        return match flujo {
            DireccionFlujo::Salida => "Sin presupuesto de gastos este mes".to_string(),
            DireccionFlujo::Entrada => "Sin presupuesto de ingresos este mes".to_string(),
        };
    }

    let pres = formatear_dinero(totales.presupuestado, moneda, formato);
    let detalle_dif = etiqueta_desviacion_flujo(totales.diferencia(flujo), flujo, moneda, formato);

    if incluir_porcentaje {
        let pct = totales
            .porcentaje_ejecucion()
            .map(formatear_porcentaje)
            .unwrap_or_else(|| "0 %".to_string());
        format!("Meta: {} ({}) · {}", pres, pct, detalle_dif)
    } else {
        format!("Meta: {} · {}", pres, detalle_dif)
    }
}

pub fn mensaje_pendientes_excluidos(cantidad: usize, compacto: bool) -> Option<String> {
    if cantidad == 0 {
        return None;
    }
    Some(match (cantidad, compacto) {
        (1, true) => "Solo movimientos completados · 1 pendiente excluido".to_string(),
        (n, true) => format!("Solo movimientos completados · {n} pendientes excluidos"),
        (1, false) => {
            "1 movimiento pendiente en este mes no se incluye en el real hasta completarse."
                .to_string()
        }
        (n, false) => format!(
            "{n} movimientos pendientes en este mes no se incluyen en el real hasta completarse."
        ),
    })
}

pub fn etiqueta_conteo_pagos(cuotas_pagadas: u16) -> String {
    if cuotas_pagadas == 1 {
        "1 pago".to_string()
    } else {
        format!("{cuotas_pagadas} pagos")
    }
}

pub fn formatear_plazo_cuotas(mov: &Movimiento) -> Option<String> {
    mov.periodo_inicio_cuotas().map(|inicio| {
        let fin = mov.periodo_fin_estipulado();
        if inicio == fin {
            formatear_periodo(inicio)
        } else {
            format!("{} – {}", formatear_periodo(inicio), formatear_periodo(fin))
        }
    })
}

pub fn etiqueta_deuda_vinculada(deuda: &Movimiento) -> String {
    if deuda.descripcion.is_empty() {
        format!("Deuda #{}", deuda.id)
    } else {
        format!("#{} · {}", deuda.id, deuda.descripcion)
    }
}

pub fn etiqueta_pago_deuda(deuda: &Movimiento) -> String {
    if deuda.descripcion.is_empty() {
        format!("Pago de deuda #{}", deuda.id)
    } else {
        format!("Pago de deuda #{} · {}", deuda.id, deuda.descripcion)
    }
}

pub fn subtitulo_progreso_deuda(
    progreso: &ProgresoDeuda,
    moneda: &Moneda,
    formato: FormatoNumero,
) -> Option<String> {
    let avance = match progreso.cuotas_totales {
        Some(total) => format!("Cuotas {}/{}", progreso.cuotas_pagadas, total),
        None if progreso.cuotas_pagadas > 0 => etiqueta_conteo_pagos(progreso.cuotas_pagadas),
        None => return None,
    };
    if progreso.saldada() {
        return Some(format!("Saldada · {avance}"));
    }
    let restante = formatear_dinero(progreso.saldo_pendiente, moneda, formato);
    Some(format!("{avance} · Restan {restante}"))
}

pub fn sugerir_descripcion_pago(deuda: &Movimiento, progreso: Option<ProgresoDeuda>) -> String {
    let base = if deuda.descripcion.is_empty() {
        format!("deuda #{}", deuda.id)
    } else {
        deuda.descripcion.clone()
    };
    match progreso.and_then(|p| {
        p.cuotas_totales
            .map(|total| (p.cuotas_pagadas.saturating_add(1), total))
    }) {
        Some((siguiente, total)) => format!("Cuota {siguiente}/{total} · {base}"),
        None => format!("Pago · {base}"),
    }
}

pub fn parsear_cuotas_opcional(texto: &str) -> Result<Option<u16>, &'static str> {
    let limpio = texto.trim();
    if limpio.is_empty() {
        return Ok(None);
    }
    let valor: u16 = limpio
        .parse()
        .ok()
        .filter(|&v| v > 0)
        .ok_or("Las cuotas deben ser un número entero mayor que cero.")?;
    Ok(Some(valor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use FormatoNumero::{ComaDecimal, PuntoDecimal};

    #[test]
    fn formatos_monetarios_sin_perdida() {
        assert_eq!(
            formatear_monto_editable(1_000_000_050, 2, ComaDecimal),
            "10.000.000,50"
        );
        assert_eq!(
            parsear_monto("10.000.000", 0, false, ComaDecimal),
            Ok(10_000_000)
        );
        assert_eq!(parsear_monto("125.5", 2, false, PuntoDecimal), Ok(12_550));
        assert_eq!(parsear_monto("-10.25", 2, true, PuntoDecimal), Ok(-1_025));
        assert!(parsear_monto("-10", 2, false, PuntoDecimal).is_err());
        assert!(parsear_monto("10.5", 0, false, PuntoDecimal).is_err());
        for formato in FormatoNumero::TODOS {
            for valor in [i64::MIN, -123456, 0, 5, 10000, i64::MAX] {
                for d in [0, 2, 6] {
                    let texto = formatear_monto_editable(valor, d, formato);
                    assert_eq!(parsear_monto(&texto, d, true, formato), Ok(valor));
                }
            }
        }
        for invalido in [
            "12.50",
            "1.00.000",
            "1,25.0",
            "1,234",
            "1,,2",
            "1,",
            "--1",
            "9223372036854775808",
        ] {
            assert!(parsear_monto(invalido, 2, true, ComaDecimal).is_err());
        }
    }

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

        assert_eq!(
            formatear_dinero(125_050, &usd, PuntoDecimal),
            "1,250.50 USD"
        );
        assert_eq!(formatear_dinero(-500, &usd, PuntoDecimal), "-5.00 USD");
        assert_eq!(
            formatear_dinero(1_500_000, &cop, PuntoDecimal),
            "1,500,000 COP"
        );
    }

    #[test]
    fn formatea_periodo_porcentaje_y_diferencia() {
        let dic = PeriodoMensual::nuevo(2026, 12).unwrap();
        assert_eq!(formatear_periodo(dic), "Diciembre 2026");
        assert_eq!(formatear_porcentaje(85.4), "85 %");
        assert_eq!(formatear_porcentaje(-5.0), "0 %");

        let usd = Moneda {
            codigo: "USD".into(),
            decimales: 2,
        };
        assert_eq!(
            formatear_diferencia_con_signo(12_500, &usd, PuntoDecimal),
            "+125.00 USD"
        );
        assert_eq!(
            formatear_diferencia_con_signo(-5_000, &usd, PuntoDecimal),
            "-50.00 USD"
        );
        assert_eq!(
            formatear_diferencia_con_signo(0, &usd, PuntoDecimal),
            "0.00 USD"
        );
        assert_eq!(
            etiqueta_estado_presupuesto(
                EstadoEjecucionPresupuesto::Excedido,
                &DireccionFlujo::Salida
            ),
            "Excedido"
        );
        assert_eq!(
            etiqueta_estado_presupuesto(
                EstadoEjecucionPresupuesto::EnRango,
                &DireccionFlujo::Entrada
            ),
            "Alcanzado"
        );

        let totales_gasto = TotalesFlujoPresupuesto {
            presupuestado: 50_000,
            real: 60_000,
            sin_categoria: 0,
        };
        assert_eq!(
            resumen_meta_flujo(
                &totales_gasto,
                &DireccionFlujo::Salida,
                &usd,
                PuntoDecimal,
                true
            ),
            "Meta: 500.00 USD (120 %) · Excedido: 100.00 USD"
        );
        assert_eq!(
            resumen_meta_flujo(
                &totales_gasto,
                &DireccionFlujo::Salida,
                &usd,
                PuntoDecimal,
                false
            ),
            "Meta: 500.00 USD · Excedido: 100.00 USD"
        );
        assert_eq!(mensaje_pendientes_excluidos(0, true), None);
        assert_eq!(
            mensaje_pendientes_excluidos(1, true).as_deref(),
            Some("Solo movimientos completados · 1 pendiente excluido")
        );
        assert_eq!(
            mensaje_pendientes_excluidos(2, false).as_deref(),
            Some("2 movimientos pendientes en este mes no se incluyen en el real hasta completarse.")
        );

        let cop = Moneda {
            codigo: "COP".into(),
            decimales: 0,
        };
        assert_eq!(
            formatear_dinero_absoluto(i64::MIN, &cop, PuntoDecimal),
            "9,223,372,036,854,775,808 COP"
        );
        assert_eq!(
            etiqueta_desviacion_flujo(i64::MIN, &DireccionFlujo::Salida, &cop, PuntoDecimal),
            "Excedido: 9,223,372,036,854,775,808 COP"
        );
        assert_eq!(
            etiqueta_desviacion_flujo(i64::MIN, &DireccionFlujo::Entrada, &cop, ComaDecimal),
            "Faltante: 9.223.372.036.854.775.808 COP"
        );
    }

    #[test]
    fn formatea_porcentaje_decimal_y_escala_monetaria_sin_invertir_signo() {
        assert_eq!(
            formatear_porcentaje_decimal(0.04, ComaDecimal, true),
            "< 0,1 %"
        );
        assert_eq!(
            formatear_porcentaje_decimal(-0.04, ComaDecimal, true),
            "> -0,1 %"
        );
        assert_eq!(
            formatear_porcentaje_decimal(-0.0, ComaDecimal, true),
            "0 %"
        );
        assert_eq!(
            formatear_porcentaje_decimal(-12.5, ComaDecimal, false),
            "-12,5 %"
        );
        assert_eq!(
            formatear_porcentaje_decimal(30.0, ComaDecimal, false),
            "30 %"
        );
        assert_eq!(
            formatear_porcentaje_decimal(8.5, PuntoDecimal, true),
            "+8.5 %"
        );

        assert_eq!(formatear_escala_monetaria(1_200_000, 0, ComaDecimal), "1,2 M");
        assert_eq!(formatear_escala_monetaria(1_200_000, 2, ComaDecimal), "12 mil");
        assert_eq!(formatear_escala_monetaria(1, 2, PuntoDecimal), "0.01");
    }

    #[test]
    fn formatea_etiquetas_plazos_y_progreso_de_deudas() {
        use gfp_dominio::entidades::{CuentaId, Dinero, MovimientoId};

        let cop = Moneda {
            codigo: "COP".into(),
            decimales: 0,
        };
        let mut deuda = Movimiento {
            id: MovimientoId(7),
            fecha: NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            monto: Dinero {
                monto: 300_000,
                moneda: cop.clone(),
            },
            cuenta_id: CuentaId(1),
            categoria_id: None,
            transaccion: ClasificacionTransaccion::Gasto,
            tipo: DireccionFlujo::Salida,
            descripcion: String::new(),
            estado: EstadoTransaccion::Pendiente,
            movimiento_asociado_id: None,
            deuda_id: None,
            cuotas_totales: None,
        };

        assert_eq!(etiqueta_conteo_pagos(0), "0 pagos");
        assert_eq!(etiqueta_conteo_pagos(1), "1 pago");
        assert_eq!(etiqueta_conteo_pagos(3), "3 pagos");

        assert_eq!(formatear_plazo_cuotas(&deuda), None);
        deuda.cuotas_totales = Some(1);
        assert_eq!(
            formatear_plazo_cuotas(&deuda).as_deref(),
            Some("Febrero 2026")
        );
        deuda.cuotas_totales = Some(3);
        assert_eq!(
            formatear_plazo_cuotas(&deuda).as_deref(),
            Some("Febrero 2026 – Abril 2026")
        );

        assert_eq!(etiqueta_deuda_vinculada(&deuda), "Deuda #7");
        assert_eq!(etiqueta_pago_deuda(&deuda), "Pago de deuda #7");
        assert_eq!(sugerir_descripcion_pago(&deuda, None), "Pago · deuda #7");

        deuda.descripcion = "Portátil".into();
        assert_eq!(etiqueta_deuda_vinculada(&deuda), "#7 · Portátil");
        assert_eq!(etiqueta_pago_deuda(&deuda), "Pago de deuda #7 · Portátil");

        let prog_libre_sin_pagos = ProgresoDeuda {
            monto_total: 300_000,
            monto_pagado: 0,
            saldo_pendiente: 300_000,
            excedente: 0,
            cuotas_pagadas: 0,
            cuotas_totales: None,
        };
        assert_eq!(
            subtitulo_progreso_deuda(&prog_libre_sin_pagos, &cop, ComaDecimal),
            None
        );

        let prog_libre_un_pago = ProgresoDeuda {
            monto_pagado: 100_000,
            saldo_pendiente: 200_000,
            cuotas_pagadas: 1,
            ..prog_libre_sin_pagos
        };
        assert_eq!(
            subtitulo_progreso_deuda(&prog_libre_un_pago, &cop, ComaDecimal).as_deref(),
            Some("1 pago · Restan 200.000 COP")
        );

        let prog_cuotas = ProgresoDeuda {
            monto_pagado: 100_000,
            saldo_pendiente: 200_000,
            cuotas_pagadas: 1,
            cuotas_totales: Some(3),
            ..prog_libre_sin_pagos
        };
        assert_eq!(
            subtitulo_progreso_deuda(&prog_cuotas, &cop, ComaDecimal).as_deref(),
            Some("Cuotas 1/3 · Restan 200.000 COP")
        );
        assert_eq!(
            sugerir_descripcion_pago(&deuda, Some(prog_cuotas)),
            "Cuota 2/3 · Portátil"
        );

        let prog_saldada = ProgresoDeuda {
            monto_pagado: 300_000,
            saldo_pendiente: 0,
            cuotas_pagadas: 3,
            cuotas_totales: Some(3),
            ..prog_libre_sin_pagos
        };
        assert_eq!(
            subtitulo_progreso_deuda(&prog_saldada, &cop, ComaDecimal).as_deref(),
            Some("Saldada · Cuotas 3/3")
        );

        let prog_max = ProgresoDeuda {
            cuotas_pagadas: u16::MAX,
            cuotas_totales: Some(u16::MAX),
            ..prog_saldada
        };
        assert_eq!(
            sugerir_descripcion_pago(&deuda, Some(prog_max)),
            "Cuota 65535/65535 · Portátil"
        );
    }

    #[test]
    fn parsea_cuotas_opcionales_validas_e_invalidas() {
        assert_eq!(parsear_cuotas_opcional(""), Ok(None));
        assert_eq!(parsear_cuotas_opcional("   "), Ok(None));
        assert_eq!(parsear_cuotas_opcional(" 12 "), Ok(Some(12)));
        for invalido in ["0", "-1", "abc", "70000"] {
            assert_eq!(
                parsear_cuotas_opcional(invalido),
                Err("Las cuotas deben ser un número entero mayor que cero."),
                "valor={invalido}"
            );
        }
    }
}
