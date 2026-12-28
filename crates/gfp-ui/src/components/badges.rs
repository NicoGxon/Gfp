use gfp_dominio::entidades::{
    ClasificacionTransaccion, DireccionFlujo, EstadoEjecucionPresupuesto, EstadoTransaccion,
    TipoCuenta,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::tag::Tag;
use gpui_kit::*;

use crate::format::{
    etiqueta_clasificacion, etiqueta_estado, etiqueta_estado_presupuesto, etiqueta_flujo,
    etiqueta_tipo_cuenta,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TonoSemantico {
    Exito,
    Peligro,
    Aviso,
    Info,
}

impl TonoSemantico {
    pub fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Self::Exito => theme.success,
            Self::Peligro => theme.danger,
            Self::Aviso => theme.warning,
            Self::Info => theme.info,
        }
    }

    pub fn tag(self) -> Tag {
        match self {
            Self::Exito => Tag::success(),
            Self::Peligro => Tag::danger(),
            Self::Aviso => Tag::warning(),
            Self::Info => Tag::info(),
        }
    }
}

pub fn tono_flujo(flujo: &DireccionFlujo) -> TonoSemantico {
    match flujo {
        DireccionFlujo::Entrada => TonoSemantico::Exito,
        DireccionFlujo::Salida => TonoSemantico::Peligro,
    }
}

pub fn tono_estado(estado: &EstadoTransaccion) -> TonoSemantico {
    match estado {
        EstadoTransaccion::Completado => TonoSemantico::Exito,
        EstadoTransaccion::Pendiente => TonoSemantico::Aviso,
    }
}

pub fn icono_tipo_cuenta(tipo: &TipoCuenta) -> IconName {
    match tipo {
        TipoCuenta::Efectivo => IconName::Banknote,
        TipoCuenta::Banco => IconName::Landmark,
        TipoCuenta::TarjetaCredito => IconName::CreditCard,
        TipoCuenta::Inversion => IconName::TrendingUp,
    }
}

pub fn tag_tipo_cuenta(tipo: &TipoCuenta) -> Tag {
    Tag::secondary().child(etiqueta_tipo_cuenta(tipo))
}

pub fn tag_clasificacion(clasificacion: &ClasificacionTransaccion) -> Tag {
    let tono = match clasificacion {
        ClasificacionTransaccion::Ingreso => TonoSemantico::Exito,
        ClasificacionTransaccion::Gasto => TonoSemantico::Peligro,
        ClasificacionTransaccion::Transferencia => TonoSemantico::Info,
    };
    tono.tag().child(etiqueta_clasificacion(clasificacion))
}

pub fn tag_flujo(flujo: &DireccionFlujo) -> Tag {
    tono_flujo(flujo).tag().child(etiqueta_flujo(flujo))
}

pub fn tag_estado(estado: &EstadoTransaccion) -> Tag {
    tono_estado(estado)
        .tag()
        .outline()
        .child(etiqueta_estado(estado))
}

pub fn tag_estado_presupuesto(estado: EstadoEjecucionPresupuesto, flujo: &DireccionFlujo) -> Tag {
    let tag = match estado {
        EstadoEjecucionPresupuesto::EnRango => Tag::success().outline(),
        EstadoEjecucionPresupuesto::Atencion => Tag::warning().outline(),
        EstadoEjecucionPresupuesto::Excedido => Tag::danger(),
        EstadoEjecucionPresupuesto::SinPresupuesto => Tag::secondary(),
    };
    tag.child(etiqueta_estado_presupuesto(estado, flujo))
}

pub fn color_diferencia_presupuesto(diferencia: i64, neutro: Hsla, cx: &App) -> Hsla {
    let theme = cx.theme();
    if diferencia < 0 {
        theme.danger
    } else if diferencia > 0 {
        theme.success
    } else {
        neutro
    }
}

pub fn barra_progreso(porcentaje: f64, color: Hsla, cx: &App) -> Div {
    let theme = cx.theme();
    let fraccion = (porcentaje / 100.0).clamp(0.0, 1.0) as f32;

    div()
        .h(rems(0.375))
        .w_full()
        .rounded(theme.radius)
        .bg(theme.secondary)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(fraccion))
                .rounded(theme.radius)
                .bg(color),
        )
}

pub fn barra_progreso_presupuesto(
    porcentaje: Option<f64>,
    estado: EstadoEjecucionPresupuesto,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let color = match estado {
        EstadoEjecucionPresupuesto::EnRango => theme.success,
        EstadoEjecucionPresupuesto::Atencion => theme.warning,
        EstadoEjecucionPresupuesto::Excedido => theme.danger,
        EstadoEjecucionPresupuesto::SinPresupuesto => theme.muted_foreground,
    };

    barra_progreso(porcentaje.unwrap_or(0.0), color, cx)
}

#[cfg(test)]
mod tests {
    use gfp_dominio::entidades::{DireccionFlujo, EstadoTransaccion};

    use super::{TonoSemantico, tono_estado, tono_flujo};

    #[test]
    fn mapea_flujo_y_estado_a_tonos_semanticos() {
        assert_eq!(tono_flujo(&DireccionFlujo::Salida), TonoSemantico::Peligro);
        assert_eq!(tono_flujo(&DireccionFlujo::Entrada), TonoSemantico::Exito);
        assert_eq!(
            tono_estado(&EstadoTransaccion::Completado),
            TonoSemantico::Exito
        );
        assert_eq!(
            tono_estado(&EstadoTransaccion::Pendiente),
            TonoSemantico::Aviso
        );
    }
}
