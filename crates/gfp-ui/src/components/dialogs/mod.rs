mod confirmacion;
mod formulario;
mod ventana;

use gpui_kit::{Rems, rems};

/// Anchos semánticos reutilizables para ventanas modales en unidades `rem`.
pub const ANCHO_COMPACTO: Rems = rems(26.25);
pub const ANCHO_DETALLE: Rems = rems(28.75);
pub const ANCHO_FORMULARIO: Rems = rems(32.5);

/// Altos semánticos reutilizables para ventanas modales en unidades `rem`.
pub const ALTO_CONFIRMACION: Rems = rems(14.5);
pub const ALTO_COMPACTO: Rems = rems(22.);
pub const ALTO_DETALLE: Rems = rems(28.);
pub const ALTO_DETALLE_DEUDA: Rems = rems(35.);
pub const ALTO_FORMULARIO: Rems = rems(32.);

pub use confirmacion::{
    AvisoConfirmacion, EstiloConfirmacion, abrir_dialog_confirmar, abrir_dialog_confirmar_accion,
};
pub use formulario::{FormularioDialog, abrir_dialog_formulario};
pub(crate) use ventana::{
    CierreModal, ContenidoModal, GrupoModal, Modal, cerrar_modales_activos, enfocar_si_activo,
};
