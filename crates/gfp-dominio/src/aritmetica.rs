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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sumar_y_restar_importe_detectan_desbordamientos() {
        assert_eq!(sumar_importe(100, 50), Ok(150));
        assert_eq!(sumar_importe(i64::MAX, 1), Err(ErrorFinanzas::DesbordamientoMonto));
        assert_eq!(sumar_importe(i64::MIN, -1), Err(ErrorFinanzas::DesbordamientoMonto));

        assert_eq!(restar_importe(100, 150), Ok(-50));
        assert_eq!(restar_importe(i64::MIN, 1), Err(ErrorFinanzas::DesbordamientoMonto));
        assert_eq!(restar_importe(i64::MAX, -1), Err(ErrorFinanzas::DesbordamientoMonto));
    }

    #[test]
    fn acumular_positivo_valida_signo_y_desbordamiento() {
        let mut total = 10;
        assert_eq!(acumular_positivo(&mut total, 0), Err(ErrorFinanzas::MontoInvalido(0)));
        assert_eq!(acumular_positivo(&mut total, -5), Err(ErrorFinanzas::MontoInvalido(-5)));
        assert_eq!(total, 10);

        acumular_positivo(&mut total, 25).unwrap();
        assert_eq!(total, 35);

        let mut al_limite = i64::MAX;
        assert_eq!(
            acumular_positivo(&mut al_limite, 1),
            Err(ErrorFinanzas::DesbordamientoMonto)
        );
        assert_eq!(al_limite, i64::MAX);
    }

    #[test]
    fn importe_desde_i128_acepta_limites_y_rechaza_fuera_de_rango() {
        assert_eq!(importe_desde_i128(i128::from(i64::MIN)), Ok(i64::MIN));
        assert_eq!(importe_desde_i128(i128::from(i64::MAX)), Ok(i64::MAX));
        assert_eq!(
            importe_desde_i128(i128::from(i64::MAX) + 1),
            Err(ErrorFinanzas::DesbordamientoMonto)
        );
        assert_eq!(
            importe_desde_i128(i128::from(i64::MIN) - 1),
            Err(ErrorFinanzas::DesbordamientoMonto)
        );
    }

    #[test]
    fn diferencia_no_negativos_cubre_extremos_exactos() {
        assert_eq!(diferencia_no_negativos(0, 0), 0);
        assert_eq!(diferencia_no_negativos(i64::MAX, 0), i64::MAX);
        assert_eq!(diferencia_no_negativos(0, i64::MAX), i64::MIN + 1);
    }
}
