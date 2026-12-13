use crate::app::Seccion;

/// Valores del borrador, independientes de las etiquetas y de los controles de GPUI.
#[derive(Clone)]
pub(super) struct Preferencias {
    pub tema: Tema,
    pub bordes: Bordes,
    pub fuente_ui: FuenteUi,
    pub fuente_mono: FuenteMono,
    pub tamano_px: u8,
    pub vista_inicial: Seccion,
    pub barra_colapsada: bool,
    pub fecha: Fecha,
    pub numero: Numero,
    pub moneda: Option<String>,
}

impl Preferencias {
    pub fn nuevas(oscuro: bool, monedas: &[String]) -> Self {
        Self {
            tema: if oscuro { Tema::Dark } else { Tema::Light },
            bordes: Bordes::Estandar,
            fuente_ui: FuenteUi::Predeterminada,
            fuente_mono: FuenteMono::Predeterminada,
            tamano_px: 16,
            vista_inicial: Seccion::Resumen,
            barra_colapsada: false,
            fecha: Fecha::Iso,
            numero: Numero::PuntoDecimal,
            moneda: monedas.first().cloned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tema {
    Light,
    Dark,
    CatppuccinMocha,
    CatppuccinLatte,
    GruvboxDark,
    GruvboxLight,
    Neon,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bordes {
    Cuadrado,
    Estandar,
    Redondeado,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FuenteUi {
    Predeterminada,
    Inter,
    Personalizada,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FuenteMono {
    Predeterminada,
    JetBrainsMono,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fecha {
    Iso,
    Latam,
    Usa,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Numero {
    PuntoDecimal,
    ComaDecimal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_monedas_no_se_inventa_un_codigo() {
        let preferencias = Preferencias::nuevas(false, &[]);
        assert_eq!(preferencias.tema, Tema::Light);
        assert_eq!(preferencias.moneda, None);
    }

    #[test]
    fn respeta_el_tema_y_el_orden_del_catalogo() {
        let preferencias = Preferencias::nuevas(true, &["USD".into(), "EUR".into()]);
        assert_eq!(preferencias.tema, Tema::Dark);
        assert_eq!(preferencias.moneda.as_deref(), Some("USD"));
    }
}
