use crate::entidades::{
    CategoriaId, ClasificacionTransaccion, Cuenta, CuentaId, Dinero, DireccionFlujo,
    EstadoTransaccion, Movimiento, MovimientoId, NaiveDate, NuevoMovimiento, ProgresoDeuda,
    TipoCuenta,
};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCategorias, RepositorioCuentas, RepositorioMovimientos};

#[derive(Debug, Clone)]
pub struct SolicitudMovimiento {
    pub cuenta_id: CuentaId,
    pub categoria_id: Option<CategoriaId>,
    pub fecha: NaiveDate,
    pub monto: Dinero,
    pub transaccion: ClasificacionTransaccion,
    pub tipo: DireccionFlujo,
    pub descripcion: String,
    pub estado: EstadoTransaccion,
    pub cuotas_totales: Option<u16>,
}

pub struct ServicioMovimientos;

impl ServicioMovimientos {
    pub fn registrar<C, Cat, M>(
        repo_cuentas: &mut C,
        repo_categorias: &Cat,
        repo_movimientos: &mut M,
        solicitud: SolicitudMovimiento,
    ) -> Result<Movimiento, ErrorFinanzas>
    where
        C: RepositorioCuentas,
        Cat: RepositorioCategorias,
        M: RepositorioMovimientos,
    {
        validar_categoria(repo_categorias, solicitud.categoria_id, &solicitud.tipo)?;

        Self::registrar_interno(repo_cuentas, repo_movimientos, solicitud, None, None)
    }

    pub(crate) fn registrar_interno<C: RepositorioCuentas, M: RepositorioMovimientos>(
        repo_cuentas: &mut C,
        repo_movimientos: &mut M,
        solicitud: SolicitudMovimiento,
        movimiento_asociado_id: Option<MovimientoId>,
        deuda_id: Option<MovimientoId>,
    ) -> Result<Movimiento, ErrorFinanzas> {
        if solicitud.monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(solicitud.monto.monto));
        }

        let mut cuenta = repo_cuentas
            .obtener(solicitud.cuenta_id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(solicitud.cuenta_id))?;

        validar_cuotas(
            &cuenta,
            &solicitud.transaccion,
            &solicitud.tipo,
            solicitud.cuotas_totales,
        )?;

        if afecta_saldo(&cuenta.tipo, &solicitud.transaccion, &solicitud.estado) {
            cuenta.aplicar_flujo(&solicitud.monto, &solicitud.tipo)?;
            repo_cuentas.actualizar(cuenta)?;
        } else {
            cuenta.validar_moneda(&solicitud.monto.moneda)?;
        }

        let nuevo = NuevoMovimiento {
            fecha: solicitud.fecha,
            monto: solicitud.monto,
            cuenta_id: solicitud.cuenta_id,
            categoria_id: solicitud.categoria_id,
            transaccion: solicitud.transaccion,
            tipo: solicitud.tipo,
            descripcion: solicitud.descripcion,
            estado: solicitud.estado,
            movimiento_asociado_id,
            deuda_id,
            cuotas_totales: solicitud.cuotas_totales,
        };

        repo_movimientos.guardar(nuevo)
    }

    pub(crate) fn sincronizar_estado_deuda<M: RepositorioMovimientos>(
        repo_movimientos: &mut M,
        deuda_id: MovimientoId,
    ) -> Result<Option<Movimiento>, ErrorFinanzas> {
        let Some(mut deuda) = repo_movimientos.obtener(deuda_id)? else {
            return Ok(None);
        };
        let pagos = repo_movimientos.listar_por_deuda(deuda_id)?;
        let nuevo_estado = if ProgresoDeuda::calcular(&deuda, &pagos).saldada() {
            EstadoTransaccion::Completado
        } else {
            EstadoTransaccion::Pendiente
        };
        if deuda.estado != nuevo_estado {
            deuda.estado = nuevo_estado;
            let actualizado = repo_movimientos.actualizar(deuda)?;
            return Ok(Some(actualizado));
        }
        Ok(Some(deuda))
    }

    pub fn listar<M: RepositorioMovimientos>(repo: &M) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn listar_por_cuenta<M: RepositorioMovimientos>(
        repo: &M,
        cuenta_id: CuentaId,
    ) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar_por_cuenta(cuenta_id)
    }

    pub fn listar_por_deuda<M: RepositorioMovimientos>(
        repo: &M,
        deuda_id: MovimientoId,
    ) -> Result<Vec<Movimiento>, ErrorFinanzas> {
        repo.listar_por_deuda(deuda_id)
    }

    pub fn obtener<M: RepositorioMovimientos>(
        repo: &M,
        id: MovimientoId,
    ) -> Result<Option<Movimiento>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn actualizar<C, Cat, M>(
        repo_cuentas: &mut C,
        repo_categorias: &Cat,
        repo_movimientos: &mut M,
        id: MovimientoId,
        solicitud: SolicitudMovimiento,
    ) -> Result<Movimiento, ErrorFinanzas>
    where
        C: RepositorioCuentas,
        Cat: RepositorioCategorias,
        M: RepositorioMovimientos,
    {
        if solicitud.monto.monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(solicitud.monto.monto));
        }

        validar_categoria(repo_categorias, solicitud.categoria_id, &solicitud.tipo)?;

        let anterior = repo_movimientos
            .obtener(id)?
            .ok_or(ErrorFinanzas::MovimientoNoEncontrado(id))?;

        let tiene_pagos = repo_movimientos.tiene_pagos_vinculados(id)?;
        validar_edicion_vinculos_deuda(&anterior, &solicitud, tiene_pagos)?;
        aplicar_cambio_saldos(repo_cuentas, &anterior, &solicitud)?;

        let deuda_vinculada = anterior.deuda_id;
        let actualizado = repo_movimientos.actualizar(Movimiento {
            id,
            fecha: solicitud.fecha,
            monto: solicitud.monto,
            cuenta_id: solicitud.cuenta_id,
            categoria_id: solicitud.categoria_id,
            transaccion: solicitud.transaccion,
            tipo: solicitud.tipo,
            descripcion: solicitud.descripcion,
            estado: solicitud.estado,
            movimiento_asociado_id: anterior.movimiento_asociado_id,
            deuda_id: deuda_vinculada,
            cuotas_totales: solicitud.cuotas_totales,
        })?;

        // Una deuda con pagos vinculados es siempre un gasto en TarjetaCredito,
        // por lo que sincronizar su estado no altera el saldo de la tarjeta.
        if tiene_pagos
            && let Some(sincronizado) = Self::sincronizar_estado_deuda(repo_movimientos, id)?
        {
            return Ok(sincronizado);
        }
        if let Some(deuda_id) = deuda_vinculada {
            Self::sincronizar_estado_deuda(repo_movimientos, deuda_id)?;
        }

        Ok(actualizado)
    }

    pub fn eliminar<C: RepositorioCuentas, M: RepositorioMovimientos>(
        repo_cuentas: &mut C,
        repo_movimientos: &mut M,
        id: MovimientoId,
    ) -> Result<Movimiento, ErrorFinanzas> {
        let anterior = repo_movimientos
            .obtener(id)?
            .ok_or(ErrorFinanzas::MovimientoNoEncontrado(id))?;

        if repo_movimientos.tiene_pagos_vinculados(id)? {
            return Err(ErrorFinanzas::DeudaConPagosVinculados(id));
        }

        let asociado = match anterior.movimiento_asociado_id {
            Some(asociado_id) if asociado_id != id => repo_movimientos.obtener(asociado_id)?,
            _ => None,
        };

        if let Some(ref mov_asociado) = asociado
            && repo_movimientos.tiene_pagos_vinculados(mov_asociado.id)?
        {
            return Err(ErrorFinanzas::DeudaConPagosVinculados(mov_asociado.id));
        }

        revertir_efecto_en_cuenta(repo_cuentas, &anterior)?;

        if let Some(ref mov_asociado) = asociado {
            revertir_efecto_en_cuenta(repo_cuentas, mov_asociado)?;
        }

        let deuda_a_sincronizar = anterior
            .deuda_id
            .or_else(|| asociado.as_ref().and_then(|m| m.deuda_id));

        let eliminado = repo_movimientos.eliminar(id)?;

        if let Some(mov_asociado) = asociado {
            repo_movimientos.eliminar(mov_asociado.id)?;
        }

        if let Some(deuda_id) = deuda_a_sincronizar {
            Self::sincronizar_estado_deuda(repo_movimientos, deuda_id)?;
        }

        Ok(eliminado)
    }
}

/// En el modelo de tarjeta de crédito, un gasto genera deuda inmediata sobre el saldo de la tarjeta
/// aunque permanezca pendiente de pago por cuotas; para otras cuentas solo los completados afectan saldo.
pub(crate) fn afecta_saldo(
    tipo_cuenta: &TipoCuenta,
    transaccion: &ClasificacionTransaccion,
    estado: &EstadoTransaccion,
) -> bool {
    *estado == EstadoTransaccion::Completado
        || (*tipo_cuenta == TipoCuenta::TarjetaCredito
            && *transaccion == ClasificacionTransaccion::Gasto)
}

fn validar_categoria<Cat: RepositorioCategorias>(
    repo_categorias: &Cat,
    categoria_id: Option<CategoriaId>,
    tipo: &DireccionFlujo,
) -> Result<(), ErrorFinanzas> {
    if let Some(cat_id) = categoria_id {
        let categoria = repo_categorias
            .obtener(cat_id)?
            .ok_or(ErrorFinanzas::CategoriaNoEncontrada(cat_id))?;
        if categoria.tipo != *tipo {
            return Err(ErrorFinanzas::CategoriaIncompatible {
                categoria_id: cat_id,
                esperado: categoria.tipo,
                recibido: tipo.clone(),
            });
        }
    }
    Ok(())
}

fn validar_edicion_vinculos_deuda(
    anterior: &Movimiento,
    solicitud: &SolicitudMovimiento,
    tiene_pagos: bool,
) -> Result<(), ErrorFinanzas> {
    if tiene_pagos
        && (solicitud.cuenta_id != anterior.cuenta_id
            || solicitud.transaccion != ClasificacionTransaccion::Gasto
            || solicitud.tipo != DireccionFlujo::Salida)
    {
        return Err(ErrorFinanzas::DeudaConPagosVinculados(anterior.id));
    }

    if let Some(deuda_id) = anterior.deuda_id {
        if solicitud.cuenta_id != anterior.cuenta_id {
            return Err(ErrorFinanzas::DeudaCuentaIncompatible {
                deuda_id,
                esperada: anterior.cuenta_id,
                recibida: solicitud.cuenta_id,
            });
        }
        if solicitud.transaccion != ClasificacionTransaccion::Transferencia
            || solicitud.tipo != DireccionFlujo::Entrada
        {
            return Err(ErrorFinanzas::DeudaNoElegible(deuda_id));
        }
    }

    Ok(())
}

fn aplicar_cambio_saldos<C: RepositorioCuentas>(
    repo_cuentas: &mut C,
    anterior: &Movimiento,
    solicitud: &SolicitudMovimiento,
) -> Result<(), ErrorFinanzas> {
    if solicitud.cuenta_id == anterior.cuenta_id {
        let mut cuenta = repo_cuentas
            .obtener(anterior.cuenta_id)?
            .ok_or(ErrorFinanzas::CuentaNoEncontrada(anterior.cuenta_id))?;
        validar_cuotas(
            &cuenta,
            &solicitud.transaccion,
            &solicitud.tipo,
            solicitud.cuotas_totales,
        )?;

        let mut modificada = false;
        if afecta_saldo(&cuenta.tipo, &anterior.transaccion, &anterior.estado) {
            cuenta.aplicar_flujo(&anterior.monto, &flujo_inverso(&anterior.tipo))?;
            modificada = true;
        }
        if afecta_saldo(&cuenta.tipo, &solicitud.transaccion, &solicitud.estado) {
            cuenta.aplicar_flujo(&solicitud.monto, &solicitud.tipo)?;
            modificada = true;
        } else {
            cuenta.validar_moneda(&solicitud.monto.moneda)?;
        }
        if modificada {
            repo_cuentas.actualizar(cuenta)?;
        }
        return Ok(());
    }

    let mut cta_anterior = repo_cuentas
        .obtener(anterior.cuenta_id)?
        .ok_or(ErrorFinanzas::CuentaNoEncontrada(anterior.cuenta_id))?;
    let mut cta_nueva = repo_cuentas
        .obtener(solicitud.cuenta_id)?
        .ok_or(ErrorFinanzas::CuentaNoEncontrada(solicitud.cuenta_id))?;
    validar_cuotas(
        &cta_nueva,
        &solicitud.transaccion,
        &solicitud.tipo,
        solicitud.cuotas_totales,
    )?;

    let nuevo_afecta = afecta_saldo(&cta_nueva.tipo, &solicitud.transaccion, &solicitud.estado);
    cta_nueva.validar_moneda(&solicitud.monto.moneda)?;
    if nuevo_afecta {
        cta_nueva.aplicar_flujo(&solicitud.monto, &solicitud.tipo)?;
    }

    if afecta_saldo(&cta_anterior.tipo, &anterior.transaccion, &anterior.estado) {
        cta_anterior.aplicar_flujo(&anterior.monto, &flujo_inverso(&anterior.tipo))?;
        repo_cuentas.actualizar(cta_anterior)?;
    }
    if nuevo_afecta {
        repo_cuentas.actualizar(cta_nueva)?;
    }

    Ok(())
}

fn revertir_efecto_en_cuenta<C: RepositorioCuentas>(
    repo_cuentas: &mut C,
    mov: &Movimiento,
) -> Result<(), ErrorFinanzas> {
    let mut cuenta = repo_cuentas
        .obtener(mov.cuenta_id)?
        .ok_or(ErrorFinanzas::CuentaNoEncontrada(mov.cuenta_id))?;
    if afecta_saldo(&cuenta.tipo, &mov.transaccion, &mov.estado) {
        cuenta.aplicar_flujo(&mov.monto, &flujo_inverso(&mov.tipo))?;
        repo_cuentas.actualizar(cuenta)?;
    }
    Ok(())
}

fn validar_cuotas(
    cuenta: &Cuenta,
    transaccion: &ClasificacionTransaccion,
    tipo: &DireccionFlujo,
    cuotas: Option<u16>,
) -> Result<(), ErrorFinanzas> {
    if let Some(n) = cuotas {
        if n == 0 {
            return Err(ErrorFinanzas::CuotasInvalidas(n));
        }
        if cuenta.tipo != TipoCuenta::TarjetaCredito
            || *transaccion != ClasificacionTransaccion::Gasto
            || *tipo != DireccionFlujo::Salida
        {
            return Err(ErrorFinanzas::CuotasSoloEnTarjetaCredito);
        }
    }
    Ok(())
}

fn flujo_inverso(flujo: &DireccionFlujo) -> DireccionFlujo {
    match flujo {
        DireccionFlujo::Entrada => DireccionFlujo::Salida,
        DireccionFlujo::Salida => DireccionFlujo::Entrada,
    }
}
