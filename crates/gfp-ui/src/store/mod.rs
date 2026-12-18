mod bases_de_datos;
mod categorias;
mod cuentas;
mod monedas;
mod movimientos;
mod presupuestos;

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

use gfp_config::{AparienciaConfig, Configuracion, DirectorioApp, RegistroConfig};
use gfp_db::BaseDatosSqlite;
use gfp_dominio::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Cuenta, CuentaId, EstadoTransaccion, Moneda,
    Movimiento, MovimientoId, NaiveDate, PeriodoMensual, Presupuesto, ProgresoDeuda,
    ResumenFinanciero, ResumenPresupuestoMensual, TipoCuenta,
};
use gfp_dominio::errores::ErrorFinanzas;
use gfp_dominio::servicios::categoria_servicio::ServicioCategorias;
use gfp_dominio::servicios::cuenta_servicio::ServicioCuentas;
use gfp_dominio::servicios::moneda_servicio::ServicioMonedas;
use gfp_dominio::servicios::movimiento_servicio::ServicioMovimientos;
use gfp_dominio::servicios::presupuesto_servicio::ServicioPresupuestos;
use gfp_dominio::servicios::resumen_servicio::ServicioResumen;
use gpui_kit::*;

use crate::RecargadorNivelLog;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStoreEvent {
    Actualizado,
    BaseDatosCambiada,
}

pub struct DatosResumen {
    pub financiero: ResumenFinanciero,
    pub presupuesto: Result<ResumenPresupuestoMensual, ErrorFinanzas>,
    pub recientes: Vec<Movimiento>,
}

pub(super) struct DatosCargados {
    monedas: Vec<Moneda>,
    categorias: Vec<Categoria>,
    categorias_por_id: HashMap<CategoriaId, usize>,
    cuentas: Vec<Cuenta>,
    cuentas_por_id: HashMap<CuentaId, usize>,
    movimientos: Vec<Movimiento>,
    movimientos_por_id: HashMap<MovimientoId, usize>,
    pagos_por_deuda: HashMap<MovimientoId, Vec<usize>>,
    deudas_pendientes_con_cuotas: Vec<usize>,
    presupuestos: Vec<Presupuesto>,
}

pub struct AppStore {
    directorio: DirectorioApp,
    config: Configuracion,
    db: Option<BaseDatosSqlite>,
    ruta_db: String,
    monedas: Vec<Moneda>,
    categorias: Vec<Categoria>,
    categorias_por_id: HashMap<CategoriaId, usize>,
    cuentas: Vec<Cuenta>,
    cuentas_por_id: HashMap<CuentaId, usize>,
    movimientos: Vec<Movimiento>,
    movimientos_por_id: HashMap<MovimientoId, usize>,
    pagos_por_deuda: HashMap<MovimientoId, Vec<usize>>,
    deudas_pendientes_con_cuotas: Vec<usize>,
    presupuestos: Vec<Presupuesto>,
    ultimo_error: Option<String>,
    recargador_log: Option<RecargadorNivelLog>,
}

impl EventEmitter<AppStoreEvent> for AppStore {}

impl AppStore {
    pub fn abrir(
        directorio: DirectorioApp,
        config: Configuracion,
        ruta_db: impl Into<String>,
    ) -> Result<Self, ErrorFinanzas> {
        let inicio = Instant::now();
        let ruta_db = ruta_db.into();
        let db = BaseDatosSqlite::abrir(&ruta_db)?;
        let mut store = Self {
            directorio,
            config,
            db: Some(db),
            ruta_db,
            monedas: Vec::new(),
            categorias: Vec::new(),
            categorias_por_id: HashMap::new(),
            cuentas: Vec::new(),
            cuentas_por_id: HashMap::new(),
            movimientos: Vec::new(),
            movimientos_por_id: HashMap::new(),
            pagos_por_deuda: HashMap::new(),
            deudas_pendientes_con_cuotas: Vec::new(),
            presupuestos: Vec::new(),
            ultimo_error: None,
            recargador_log: None,
        };
        store.cargar_datos()?;
        tracing::info!(
            ruta_db = %store.ruta_db,
            monedas = store.monedas.len(),
            categorias = store.categorias.len(),
            cuentas = store.cuentas.len(),
            movimientos = store.movimientos.len(),
            presupuestos = store.presupuestos.len(),
            duracion_ms = inicio.elapsed().as_millis() as u64,
            "AppStore inicializado"
        );
        Ok(store)
    }

    pub fn con_recargador_log(mut self, recargador: Option<RecargadorNivelLog>) -> Self {
        self.recargador_log = recargador;
        self
    }

    pub fn recargar(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.cargar_datos() {
            registrar_error_operacion("recargar", &err);
            self.ultimo_error = Some(err.to_string());
        }
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
    }

    /// Devuelve el subslice de movimientos dentro de `[desde, hasta]` (inclusive),
    /// aprovechando el orden `(fecha, id)` establecido en `cargar_desde`.
    pub fn movimientos_entre(&self, desde: PeriodoMensual, hasta: PeriodoMensual) -> &[Movimiento] {
        if desde > hasta || self.movimientos.is_empty() {
            return &[];
        }
        let Some(fecha_inicio) = NaiveDate::from_ymd_opt(desde.anio(), u32::from(desde.mes()), 1)
        else {
            return &[];
        };
        let inicio = self.movimientos.partition_point(|m| m.fecha < fecha_inicio);
        let siguiente = hasta.mes_siguiente();
        let fin = match NaiveDate::from_ymd_opt(siguiente.anio(), u32::from(siguiente.mes()), 1) {
            Some(fecha_fin_exclusiva) => {
                inicio
                    + self.movimientos[inicio..]
                        .partition_point(|m| m.fecha < fecha_fin_exclusiva)
            }
            None => self.movimientos.len(),
        };
        &self.movimientos[inicio..fin]
    }

    pub fn movimientos_del_periodo(&self, periodo: PeriodoMensual) -> &[Movimiento] {
        self.movimientos_entre(periodo, periodo)
    }

    /// Devuelve los movimientos del rango `[desde, hasta]` junto con las deudas pendientes
    /// en cuotas vigentes en `hasta` y todos los pagos vinculados a las deudas pendientes en curso.
    pub(super) fn movimientos_para_resumen(
        &self,
        desde: PeriodoMensual,
        hasta: PeriodoMensual,
    ) -> Cow<'_, [Movimiento]> {
        let ventana = self.movimientos_entre(desde, hasta);
        if self.deudas_pendientes_con_cuotas.is_empty() && self.pagos_por_deuda.is_empty() {
            return Cow::Borrowed(ventana);
        }

        let mut incluidos: HashSet<MovimientoId> = ventana.iter().map(|m| m.id).collect();
        let mut resultado = ventana.to_vec();

        // Incluir deudas pendientes con cuotas cuyo plazo estipulado cubra `hasta`.
        for &idx in &self.deudas_pendientes_con_cuotas {
            let mov = &self.movimientos[idx];
            if mov.vigente_como_pendiente_en(hasta) && incluidos.insert(mov.id) {
                resultado.push(mov.clone());
            }
        }

        // Incluir todos los pagos vinculados a las deudas pendientes presentes en el conjunto.
        let deudas_pendientes_ids: Vec<MovimientoId> = resultado
            .iter()
            .filter(|m| {
                m.estado == EstadoTransaccion::Pendiente
                    && self.pagos_por_deuda.contains_key(&m.id)
            })
            .map(|m| m.id)
            .collect();
        for deuda_id in deudas_pendientes_ids {
            if let Some(indices) = self.pagos_por_deuda.get(&deuda_id) {
                for &idx in indices {
                    let pago = &self.movimientos[idx];
                    if incluidos.insert(pago.id) {
                        resultado.push(pago.clone());
                    }
                }
            }
        }

        Cow::Owned(resultado)
    }

    pub fn movimiento(&self, id: MovimientoId) -> Option<&Movimiento> {
        self.movimientos_por_id
            .get(&id)
            .and_then(|&idx| self.movimientos.get(idx))
    }

    pub fn cuenta(&self, id: CuentaId) -> Option<&Cuenta> {
        self.cuentas_por_id
            .get(&id)
            .and_then(|&idx| self.cuentas.get(idx))
    }

    pub fn pagos_de_deuda(&self, deuda_id: MovimientoId) -> Vec<&Movimiento> {
        self.pagos_por_deuda
            .get(&deuda_id)
            .map(|indices| {
                indices
                    .iter()
                    .filter_map(|&idx| self.movimientos.get(idx))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn progreso_deuda(&self, deuda: &Movimiento) -> Option<ProgresoDeuda> {
        let es_tarjeta = self
            .cuenta(deuda.cuenta_id)
            .is_some_and(|c| c.tipo == TipoCuenta::TarjetaCredito);
        if !es_tarjeta || deuda.transaccion != ClasificacionTransaccion::Gasto {
            return None;
        }
        let pagos = self.pagos_de_deuda(deuda.id);
        if deuda.estado == EstadoTransaccion::Pendiente
            || deuda.cuotas_totales.is_some()
            || !pagos.is_empty()
        {
            Some(ProgresoDeuda::calcular(deuda, &pagos))
        } else {
            None
        }
    }

    pub fn deuda_vinculada_de(&self, mov: &Movimiento) -> Option<&Movimiento> {
        let deuda_id = mov.deuda_id.or_else(|| {
            mov.movimiento_asociado_id
                .and_then(|asoc_id| self.movimiento(asoc_id))
                .and_then(|asoc| asoc.deuda_id)
        })?;
        self.movimiento(deuda_id)
    }

    pub fn deudas_pendientes_tarjeta(
        &self,
        cuenta_id: CuentaId,
    ) -> Vec<(&Movimiento, ProgresoDeuda)> {
        let Some(cuenta) = self.cuenta(cuenta_id) else {
            return Vec::new();
        };
        if cuenta.tipo != TipoCuenta::TarjetaCredito {
            return Vec::new();
        }
        self.movimientos
            .iter()
            .filter(|m| {
                m.cuenta_id == cuenta_id
                    && m.transaccion == ClasificacionTransaccion::Gasto
                    && m.estado == EstadoTransaccion::Pendiente
            })
            .map(|m| {
                let pagos = self.pagos_de_deuda(m.id);
                (m, ProgresoDeuda::calcular(m, &pagos))
            })
            .collect()
    }

    /// Entrega en una sola consulta las cifras financieras, la comparativa presupuestaria
    /// y los movimientos recientes del mes y moneda elegidos.
    pub fn datos_resumen(
        &self,
        periodo: PeriodoMensual,
        hoy: NaiveDate,
        moneda: &Moneda,
        limite_recientes: usize,
    ) -> Result<DatosResumen, ErrorFinanzas> {
        let mut inicio_ventana = periodo;
        for _ in 0..5 {
            inicio_ventana = inicio_ventana.mes_anterior();
        }
        let movimientos_ventana = self.movimientos_para_resumen(inicio_ventana, periodo);
        let combinado = ServicioResumen::calcular_con_presupuesto(
            periodo,
            hoy,
            moneda.clone(),
            &self.cuentas,
            &self.categorias,
            &self.presupuestos,
            &movimientos_ventana,
        )?;
        let recientes = self
            .movimientos_del_periodo(periodo)
            .iter()
            .rev()
            .filter(|m| m.monto.moneda.codigo == moneda.codigo)
            .take(limite_recientes)
            .cloned()
            .collect();
        Ok(DatosResumen {
            financiero: combinado.financiero,
            presupuesto: combinado.presupuesto,
            recientes,
        })
    }

    pub fn directorio(&self) -> &DirectorioApp {
        &self.directorio
    }

    pub fn configuracion(&self) -> &Configuracion {
        &self.config
    }

    pub fn formato_fecha(&self) -> gfp_config::FormatoFecha {
        self.config.formato.formato_fecha
    }

    pub fn formato_numero(&self) -> gfp_config::FormatoNumero {
        self.config.formato.formato_numero
    }

    pub fn ultimo_error(&self) -> Option<&str> {
        self.ultimo_error.as_deref()
    }

    pub fn guardar_preferencias(
        &mut self,
        apariencia: AparienciaConfig,
        formato: gfp_config::FormatoConfig,
        registro: RegistroConfig,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let nivel_anterior = self.config.registro.nivel;
        if let Err(err) = self.config.guardar_preferencias(
            &self.directorio,
            apariencia,
            formato,
            registro.clone(),
        ) {
            tracing::error!(error = %err, "Error al guardar preferencias");
            return Err(err);
        }
        if registro.nivel != nivel_anterior
            && let Some(recargar) = &self.recargador_log
        {
            recargar(registro.nivel);
        }
        tracing::info!(
            nivel = registro.nivel.directiva(),
            archivo_habilitado = registro.archivo_habilitado,
            dias_retencion = registro.dias_retencion.valor(),
            "Preferencias guardadas"
        );
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(())
    }

    pub(super) fn db(&self) -> Result<&BaseDatosSqlite, ErrorFinanzas> {
        self.db.as_ref().ok_or_else(|| {
            ErrorFinanzas::Persistencia(
                "No hay una conexión activa a la base de datos. Selecciona otra base o reinicia GFP."
                    .into(),
            )
        })
    }

    pub(super) fn cargar_desde(db: &BaseDatosSqlite) -> Result<DatosCargados, ErrorFinanzas> {
        let repo_monedas = db.monedas();
        let repo_categorias = db.categorias();
        let repo_cuentas = db.cuentas();
        let repo_movimientos = db.movimientos();
        let repo_presupuestos = db.presupuestos();

        // Ordenar al cargar, no en cada render. El id desempata los movimientos del mismo día.
        let mut movimientos = ServicioMovimientos::listar(&repo_movimientos)?;
        movimientos.sort_unstable_by_key(|m| (m.fecha, m.id));
        let mut movimientos_por_id = HashMap::with_capacity(movimientos.len());
        let mut pagos_por_deuda: HashMap<MovimientoId, Vec<usize>> = HashMap::new();
        let mut deudas_pendientes_con_cuotas = Vec::new();
        for (idx, m) in movimientos.iter().enumerate() {
            movimientos_por_id.insert(m.id, idx);
            if let Some(deuda_id) = m.deuda_id {
                pagos_por_deuda.entry(deuda_id).or_default().push(idx);
            }
            if m.estado == EstadoTransaccion::Pendiente && m.cuotas_totales.is_some() {
                deudas_pendientes_con_cuotas.push(idx);
            }
        }
        let categorias = ServicioCategorias::listar(&repo_categorias)?;
        let categorias_por_id = categorias
            .iter()
            .enumerate()
            .map(|(idx, c)| (c.id, idx))
            .collect();
        let cuentas = ServicioCuentas::listar(&repo_cuentas)?;
        let cuentas_por_id = cuentas
            .iter()
            .enumerate()
            .map(|(idx, c)| (c.id, idx))
            .collect();
        Ok(DatosCargados {
            monedas: ServicioMonedas::listar(&repo_monedas)?,
            categorias,
            categorias_por_id,
            cuentas,
            cuentas_por_id,
            movimientos,
            movimientos_por_id,
            pagos_por_deuda,
            deudas_pendientes_con_cuotas,
            presupuestos: ServicioPresupuestos::listar(&repo_presupuestos)?,
        })
    }

    pub(super) fn aplicar_datos(&mut self, datos: DatosCargados) {
        self.monedas = datos.monedas;
        self.categorias = datos.categorias;
        self.categorias_por_id = datos.categorias_por_id;
        self.cuentas = datos.cuentas;
        self.cuentas_por_id = datos.cuentas_por_id;
        self.movimientos = datos.movimientos;
        self.movimientos_por_id = datos.movimientos_por_id;
        self.pagos_por_deuda = datos.pagos_por_deuda;
        self.deudas_pendientes_con_cuotas = datos.deudas_pendientes_con_cuotas;
        self.presupuestos = datos.presupuestos;
        self.ultimo_error = None;
    }

    fn cargar_datos(&mut self) -> Result<(), ErrorFinanzas> {
        let inicio = Instant::now();
        let datos = Self::cargar_desde(self.db()?)?;
        tracing::debug!(
            monedas = datos.monedas.len(),
            categorias = datos.categorias.len(),
            cuentas = datos.cuentas.len(),
            movimientos = datos.movimientos.len(),
            presupuestos = datos.presupuestos.len(),
            duracion_ms = inicio.elapsed().as_millis() as u64,
            "Datos recargados desde SQLite"
        );
        self.aplicar_datos(datos);
        Ok(())
    }

    pub(super) fn ejecutar_mutacion<T>(
        &mut self,
        operacion_nombre: &'static str,
        cx: &mut Context<Self>,
        operacion: impl FnOnce(&BaseDatosSqlite) -> Result<T, ErrorFinanzas>,
    ) -> Result<T, ErrorFinanzas> {
        let resultado = match self.db().and_then(operacion) {
            Ok(valor) => valor,
            Err(err) => {
                registrar_error_operacion(operacion_nombre, &err);
                return Err(err);
            }
        };
        if let Err(err) = self.cargar_datos() {
            registrar_error_operacion(operacion_nombre, &err);
            return Err(err);
        }
        cx.emit(AppStoreEvent::Actualizado);
        cx.notify();
        Ok(resultado)
    }

    pub(super) fn ejecutar_transaccion<T>(
        &mut self,
        operacion_nombre: &'static str,
        cx: &mut Context<Self>,
        operacion: impl FnOnce(&BaseDatosSqlite) -> Result<T, ErrorFinanzas>,
    ) -> Result<T, ErrorFinanzas> {
        self.ejecutar_mutacion(operacion_nombre, cx, |db| {
            db.ejecutar_en_transaccion(|| operacion(db))
        })
    }
}

/// Registra errores de dominio o persistencia sin exponer montos ni saldos en los logs.
pub(super) fn registrar_error_operacion(operacion: &'static str, err: &ErrorFinanzas) {
    match err {
        ErrorFinanzas::Persistencia(detalle) => {
            tracing::error!(
                operacion,
                tipo = "persistencia",
                detalle = %detalle,
                "Error de persistencia en operación"
            );
        }
        _ => {
            tracing::warn!(
                operacion,
                detalle = %resumen_error_seguro(err),
                "Operación rechazada por regla de dominio"
            );
        }
    }
}

/// Describe un `ErrorFinanzas` omitiendo cifras monetarias (montos o saldos).
pub(super) fn resumen_error_seguro(err: &ErrorFinanzas) -> String {
    match err {
        ErrorFinanzas::SaldoInsuficiente { cuenta_id, .. } => {
            format!("Saldo insuficiente en cuenta {cuenta_id}")
        }
        ErrorFinanzas::MontoInvalido(_) => "Monto inválido".into(),
        ErrorFinanzas::DesbordamientoMonto => "Desbordamiento de monto".into(),
        otro => otro.to_string(),
    }
}
