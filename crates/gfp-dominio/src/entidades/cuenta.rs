use std::fmt;

use crate::aritmetica::{restar_importe, sumar_importe};
use crate::errores::ErrorFinanzas;

use super::{Dinero, DireccionFlujo, Moneda};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CuentaId(pub i64);

impl fmt::Display for CuentaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoCuenta {
    Efectivo,
    Banco,
    TarjetaCredito,
    Inversion,
}

impl TipoCuenta {
    pub fn es_liquida(self) -> bool {
        matches!(self, Self::Efectivo | Self::Banco)
    }

    pub fn es_inversion(self) -> bool {
        matches!(self, Self::Inversion)
    }

    pub fn es_operativa(self) -> bool {
        !self.es_inversion()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cuenta {
    pub id: CuentaId,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: Moneda,
    pub saldo: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaCuenta {
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: Moneda,
    pub saldo: i64,
}

impl Cuenta {
    pub fn misma_moneda(&self, moneda: &Moneda) -> bool {
        self.moneda.codigo == moneda.codigo
    }

    pub fn validar_moneda(&self, moneda: &Moneda) -> Result<(), ErrorFinanzas> {
        if !self.misma_moneda(moneda) {
            return Err(ErrorFinanzas::MonedaIncompatible {
                esperada: self.moneda.codigo.clone(),
                recibida: moneda.codigo.clone(),
            });
        }
        Ok(())
    }

    pub fn aplicar_flujo(
        &mut self,
        monto: &Dinero,
        tipo: &DireccionFlujo,
    ) -> Result<(), ErrorFinanzas> {
        if monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(monto.monto));
        }
        self.validar_moneda(&monto.moneda)?;

        match tipo {
            DireccionFlujo::Entrada => {
                self.saldo = sumar_importe(self.saldo, monto.monto)?;
            }
            DireccionFlujo::Salida => {
                if self.tipo != TipoCuenta::TarjetaCredito && self.saldo < monto.monto {
                    return Err(ErrorFinanzas::SaldoInsuficiente {
                        cuenta_id: self.id,
                        saldo_actual: self.saldo,
                        monto_requerido: monto.monto,
                    });
                }
                self.saldo = restar_importe(self.saldo, monto.monto)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cop() -> Moneda {
        Moneda {
            codigo: "COP".into(),
            decimales: 0,
        }
    }

    fn usd() -> Moneda {
        Moneda {
            codigo: "USD".into(),
            decimales: 2,
        }
    }

    fn cuenta_de(tipo: TipoCuenta, saldo: i64) -> Cuenta {
        Cuenta {
            id: CuentaId(1),
            nombre: "Prueba".into(),
            tipo,
            moneda: cop(),
            saldo,
        }
    }

    #[test]
    fn clasificacion_de_tipos_de_cuenta() {
        assert!(TipoCuenta::Efectivo.es_liquida());
        assert!(TipoCuenta::Banco.es_liquida());
        assert!(!TipoCuenta::TarjetaCredito.es_liquida());
        assert!(!TipoCuenta::Inversion.es_liquida());

        assert!(TipoCuenta::Inversion.es_inversion());
        assert!(!TipoCuenta::Inversion.es_operativa());

        for tipo in [
            TipoCuenta::Efectivo,
            TipoCuenta::Banco,
            TipoCuenta::TarjetaCredito,
        ] {
            assert!(!tipo.es_inversion());
            assert!(tipo.es_operativa());
        }
    }

    #[test]
    fn validar_moneda_acepta_igual_y_rechaza_distinta() {
        let cta = cuenta_de(TipoCuenta::Banco, 0);
        assert!(cta.misma_moneda(&cop()));
        assert!(!cta.misma_moneda(&usd()));
        assert_eq!(cta.validar_moneda(&cop()), Ok(()));
        assert_eq!(
            cta.validar_moneda(&usd()),
            Err(ErrorFinanzas::MonedaIncompatible {
                esperada: "COP".into(),
                recibida: "USD".into(),
            })
        );
    }

    #[test]
    fn aplicar_flujo_valida_monto_moneda_y_actualiza_saldo() {
        let mut cta = cuenta_de(TipoCuenta::Banco, 100);
        let cero = Dinero {
            monto: 0,
            moneda: cop(),
        };
        let negativo = Dinero {
            monto: -10,
            moneda: cop(),
        };
        let en_usd = Dinero {
            monto: 10,
            moneda: usd(),
        };

        assert_eq!(
            cta.aplicar_flujo(&cero, &DireccionFlujo::Entrada),
            Err(ErrorFinanzas::MontoInvalido(0))
        );
        assert_eq!(
            cta.aplicar_flujo(&negativo, &DireccionFlujo::Salida),
            Err(ErrorFinanzas::MontoInvalido(-10))
        );
        assert_eq!(
            cta.aplicar_flujo(&en_usd, &DireccionFlujo::Entrada),
            Err(ErrorFinanzas::MonedaIncompatible {
                esperada: "COP".into(),
                recibida: "USD".into(),
            })
        );

        let cincuenta = Dinero {
            monto: 50,
            moneda: cop(),
        };
        cta.aplicar_flujo(&cincuenta, &DireccionFlujo::Entrada)
            .unwrap();
        assert_eq!(cta.saldo, 150);
        cta.aplicar_flujo(&cincuenta, &DireccionFlujo::Salida)
            .unwrap();
        assert_eq!(cta.saldo, 100);
    }

    #[test]
    fn aplicar_flujo_protege_saldo_en_cuentas_no_credito_y_permite_negativo_en_tarjeta() {
        let once = Dinero {
            monto: 11,
            moneda: cop(),
        };
        for tipo in [TipoCuenta::Efectivo, TipoCuenta::Banco, TipoCuenta::Inversion] {
            let mut cta = cuenta_de(tipo, 10);
            assert_eq!(
                cta.aplicar_flujo(&once, &DireccionFlujo::Salida),
                Err(ErrorFinanzas::SaldoInsuficiente {
                    cuenta_id: CuentaId(1),
                    saldo_actual: 10,
                    monto_requerido: 11,
                })
            );
            assert_eq!(cta.saldo, 10);
        }

        let uno = Dinero {
            monto: 1,
            moneda: cop(),
        };
        let mut tc = cuenta_de(TipoCuenta::TarjetaCredito, -i64::MAX);
        tc.aplicar_flujo(&uno, &DireccionFlujo::Salida).unwrap();
        assert_eq!(tc.saldo, i64::MIN);
        assert_eq!(
            tc.aplicar_flujo(&uno, &DireccionFlujo::Salida),
            Err(ErrorFinanzas::DesbordamientoMonto)
        );

        let mut max_cta = cuenta_de(TipoCuenta::Banco, i64::MAX);
        assert_eq!(
            max_cta.aplicar_flujo(&uno, &DireccionFlujo::Entrada),
            Err(ErrorFinanzas::DesbordamientoMonto)
        );
    }
}
