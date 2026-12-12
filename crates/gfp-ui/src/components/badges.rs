use gfp_dominio::entidades::{
    ClasificacionTransaccion, DireccionFlujo, EstadoTransaccion, TipoCuenta,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::tag::Tag;
use gpui_kit::*;

use crate::format::{
    etiqueta_clasificacion, etiqueta_estado, etiqueta_flujo, etiqueta_tipo_cuenta,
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
