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
    let tag = match clasificacion {
        ClasificacionTransaccion::Ingreso => Tag::success(),
        ClasificacionTransaccion::Gasto => Tag::danger(),
        ClasificacionTransaccion::Transferencia => Tag::info(),
    };
    tag.child(etiqueta_clasificacion(clasificacion))
}

pub fn tag_flujo(flujo: &DireccionFlujo) -> Tag {
    let tag = match flujo {
        DireccionFlujo::Entrada => Tag::success(),
        DireccionFlujo::Salida => Tag::danger(),
    };
    tag.child(etiqueta_flujo(flujo))
}

pub fn tag_estado(estado: &EstadoTransaccion) -> Tag {
    let tag = match estado {
        EstadoTransaccion::Completado => Tag::success().outline(),
        EstadoTransaccion::Pendiente => Tag::warning().outline(),
    };
    tag.child(etiqueta_estado(estado))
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
