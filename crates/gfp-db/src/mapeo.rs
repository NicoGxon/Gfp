use gfp_dominio::entidades::{
    ClasificacionTransaccion, DireccionFlujo, EstadoTransaccion, NaiveDate, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;

pub fn tipo_cuenta_a_str(tipo: &TipoCuenta) -> &'static str {
    match tipo {
        TipoCuenta::Efectivo => "efectivo",
        TipoCuenta::Banco => "banco",
        TipoCuenta::TarjetaCredito => "tarjeta_credito",
        TipoCuenta::Inversion => "inversion",
    }
}

pub fn str_a_tipo_cuenta(valor: &str) -> Result<TipoCuenta, ErrorFinanzas> {
    match valor {
        "efectivo" => Ok(TipoCuenta::Efectivo),
        "banco" => Ok(TipoCuenta::Banco),
        "tarjeta_credito" => Ok(TipoCuenta::TarjetaCredito),
        "inversion" => Ok(TipoCuenta::Inversion),
        _ => Err(ErrorFinanzas::Persistencia(format!(
            "Tipo de cuenta inválido: '{valor}'"
        ))),
    }
}

pub fn clasificacion_a_str(clasificacion: &ClasificacionTransaccion) -> &'static str {
    match clasificacion {
        ClasificacionTransaccion::Ingreso => "ingreso",
        ClasificacionTransaccion::Gasto => "gasto",
        ClasificacionTransaccion::Transferencia => "transferencia",
    }
}

pub fn str_a_clasificacion(valor: &str) -> Result<ClasificacionTransaccion, ErrorFinanzas> {
    match valor {
        "ingreso" => Ok(ClasificacionTransaccion::Ingreso),
        "gasto" => Ok(ClasificacionTransaccion::Gasto),
        "transferencia" => Ok(ClasificacionTransaccion::Transferencia),
        _ => Err(ErrorFinanzas::Persistencia(format!(
            "Clasificación de transacción inválida: '{valor}'"
        ))),
    }
}

pub fn direccion_a_str(direccion: &DireccionFlujo) -> &'static str {
    match direccion {
        DireccionFlujo::Entrada => "entrada",
        DireccionFlujo::Salida => "salida",
    }
}

pub fn str_a_direccion(valor: &str) -> Result<DireccionFlujo, ErrorFinanzas> {
    match valor {
        "entrada" => Ok(DireccionFlujo::Entrada),
        "salida" => Ok(DireccionFlujo::Salida),
        _ => Err(ErrorFinanzas::Persistencia(format!(
            "Dirección de flujo inválida: '{valor}'"
        ))),
    }
}

pub fn estado_a_str(estado: &EstadoTransaccion) -> &'static str {
    match estado {
        EstadoTransaccion::Pendiente => "pendiente",
        EstadoTransaccion::Completado => "completado",
    }
}

pub fn str_a_estado(valor: &str) -> Result<EstadoTransaccion, ErrorFinanzas> {
    match valor {
        "pendiente" => Ok(EstadoTransaccion::Pendiente),
        "completado" => Ok(EstadoTransaccion::Completado),
        _ => Err(ErrorFinanzas::Persistencia(format!(
            "Estado de transacción inválido: '{valor}'"
        ))),
    }
}

pub fn fecha_a_str(fecha: &NaiveDate) -> String {
    fecha.format("%Y-%m-%d").to_string()
}

pub fn str_a_fecha(valor: &str) -> Result<NaiveDate, ErrorFinanzas> {
    NaiveDate::parse_from_str(valor, "%Y-%m-%d")
        .map_err(|err| ErrorFinanzas::Persistencia(format!("Fecha inválida '{valor}': {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_tipo_cuenta() {
        let variantes = [
            TipoCuenta::Efectivo,
            TipoCuenta::Banco,
            TipoCuenta::TarjetaCredito,
            TipoCuenta::Inversion,
        ];

        for variante in variantes {
            let texto = tipo_cuenta_a_str(&variante);
            let reconstruido = str_a_tipo_cuenta(texto)
                .expect("El texto generado por tipo_cuenta_a_str debe ser válido");
            assert_eq!(reconstruido, variante);
        }
    }

    #[test]
    fn tipo_cuenta_invalido_devuelve_error_persistencia() {
        assert!(matches!(
            str_a_tipo_cuenta("cripto"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            str_a_tipo_cuenta(""),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }

    #[test]
    fn round_trip_clasificacion_transaccion() {
        let variantes = [
            ClasificacionTransaccion::Ingreso,
            ClasificacionTransaccion::Gasto,
            ClasificacionTransaccion::Transferencia,
        ];

        for variante in variantes {
            let texto = clasificacion_a_str(&variante);
            let reconstruido = str_a_clasificacion(texto)
                .expect("El texto generado por clasificacion_a_str debe ser válido");
            assert_eq!(reconstruido, variante);
        }
    }

    #[test]
    fn clasificacion_invalida_devuelve_error_persistencia() {
        assert!(matches!(
            str_a_clasificacion("ajuste_desconocido"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            str_a_clasificacion(""),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }

    #[test]
    fn round_trip_direccion_flujo() {
        let variantes = [DireccionFlujo::Entrada, DireccionFlujo::Salida];

        for variante in variantes {
            let texto = direccion_a_str(&variante);
            let reconstruido = str_a_direccion(texto)
                .expect("El texto generado por direccion_a_str debe ser válido");
            assert_eq!(reconstruido, variante);
        }
    }

    #[test]
    fn direccion_invalida_devuelve_error_persistencia() {
        assert!(matches!(
            str_a_direccion("bidireccional"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            str_a_direccion(""),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }

    #[test]
    fn round_trip_estado_transaccion() {
        let variantes = [EstadoTransaccion::Pendiente, EstadoTransaccion::Completado];

        for variante in variantes {
            let texto = estado_a_str(&variante);
            let reconstruido = str_a_estado(texto)
                .expect("El texto generado por estado_a_str debe ser válido");
            assert_eq!(reconstruido, variante);
        }
    }

    #[test]
    fn estado_invalido_devuelve_error_persistencia() {
        assert!(matches!(
            str_a_estado("cancelado"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            str_a_estado(""),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }

    #[test]
    fn round_trip_fecha_iso8601() {
        let fecha = NaiveDate::from_ymd_opt(2026, 3, 15).expect("Fecha válida");
        let texto = fecha_a_str(&fecha);
        assert_eq!(texto, "2026-03-15");

        let reconstruida = str_a_fecha(&texto).expect("Fecha ISO-8601 válida debe parsearse");
        assert_eq!(reconstruida, fecha);
    }

    #[test]
    fn fecha_invalida_devuelve_error_persistencia() {
        assert!(matches!(
            str_a_fecha("15/03/2026"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            str_a_fecha("2026-02-30"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
        assert!(matches!(
            str_a_fecha("no-es-una-fecha"),
            Err(ErrorFinanzas::Persistencia(_))
        ));
    }
}
