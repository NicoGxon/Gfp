use crate::errores::ErrorFinanzas;

pub(crate) fn sumar_importe(a: i64, b: i64) -> Result<i64, ErrorFinanzas> {
    a.checked_add(b).ok_or(ErrorFinanzas::DesbordamientoMonto)
}

pub(crate) fn restar_importe(a: i64, b: i64) -> Result<i64, ErrorFinanzas> {
    a.checked_sub(b).ok_or(ErrorFinanzas::DesbordamientoMonto)
}

pub(crate) fn acumular_positivo(total: &mut i64, monto: i64) -> Result<(), ErrorFinanzas> {
    if monto <= 0 {
        return Err(ErrorFinanzas::MontoInvalido(monto));
    }
    *total = sumar_importe(*total, monto)?;
    Ok(())
}

pub(crate) fn importe_desde_i128(valor: i128) -> Result<i64, ErrorFinanzas> {
    valor
        .try_into()
        .map_err(|_| ErrorFinanzas::DesbordamientoMonto)
}

/// Resta dos importes no negativos (`>= 0`).
/// Para todo `a, b` en `[0, i64::MAX]`, el resultado pertenece a `[i64::MIN + 1, i64::MAX]`,
/// por lo que es exacto e infalible sin saturación ni riesgo de desbordamiento.
pub(crate) fn diferencia_no_negativos(a: i64, b: i64) -> i64 {
    debug_assert!(
        a >= 0 && b >= 0,
        "se esperaban importes no negativos: a={a}, b={b}"
    );
    a - b
}
