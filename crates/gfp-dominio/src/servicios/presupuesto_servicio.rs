use std::collections::HashMap;

use crate::aritmetica::acumular_positivo;
use crate::entidades::{
    Categoria, CategoriaId, ClasificacionTransaccion, Dinero, DireccionFlujo,
    EstadoPartidaPresupuesto, EstadoTransaccion, Moneda, Movimiento, NuevoPresupuesto,
    PeriodoMensual, Presupuesto, PresupuestoId, ResumenPresupuestoMensual,
    TotalesFlujoPresupuesto,
};
use crate::errores::ErrorFinanzas;
use crate::repositorios::{RepositorioCategorias, RepositorioMonedas, RepositorioPresupuestos};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudPresupuesto {
    pub periodo: PeriodoMensual,
    pub categoria_id: CategoriaId,
    pub codigo_moneda: String,
    pub monto: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultadoCopiaPresupuesto {
    pub copiados: usize,
    pub omitidos: usize,
}

pub struct ServicioPresupuestos;

impl ServicioPresupuestos {
    pub fn crear<C, M, P>(
        repo_categorias: &C,
        repo_monedas: &M,
        repo_presupuestos: &mut P,
        solicitud: SolicitudPresupuesto,
    ) -> Result<Presupuesto, ErrorFinanzas>
    where
        C: RepositorioCategorias,
        M: RepositorioMonedas,
        P: RepositorioPresupuestos,
    {
        let moneda = validar_solicitud(repo_categorias, repo_monedas, &solicitud)?;

        if repo_presupuestos
            .obtener_por_clave(solicitud.periodo, solicitud.categoria_id, &moneda.codigo)?
            .is_some()
        {
            return Err(ErrorFinanzas::PresupuestoDuplicado {
                periodo: solicitud.periodo,
                categoria_id: solicitud.categoria_id,
                moneda_codigo: moneda.codigo,
            });
        }

        repo_presupuestos.guardar(NuevoPresupuesto {
            periodo: solicitud.periodo,
            categoria_id: solicitud.categoria_id,
            monto: Dinero {
                monto: solicitud.monto,
                moneda,
            },
        })
    }

    /// Crea o actualiza la partida presupuestada para `(periodo, categoria_id, codigo_moneda)`.
    pub fn definir<C, M, P>(
        repo_categorias: &C,
        repo_monedas: &M,
        repo_presupuestos: &mut P,
        solicitud: SolicitudPresupuesto,
    ) -> Result<Presupuesto, ErrorFinanzas>
    where
        C: RepositorioCategorias,
        M: RepositorioMonedas,
        P: RepositorioPresupuestos,
    {
        let moneda = validar_solicitud(repo_categorias, repo_monedas, &solicitud)?;

        if let Some(mut existente) = repo_presupuestos.obtener_por_clave(
            solicitud.periodo,
            solicitud.categoria_id,
            &moneda.codigo,
        )? {
            existente.monto = Dinero {
                monto: solicitud.monto,
                moneda,
            };
            return repo_presupuestos.actualizar(existente);
        }

        repo_presupuestos.guardar(NuevoPresupuesto {
            periodo: solicitud.periodo,
            categoria_id: solicitud.categoria_id,
            monto: Dinero {
                monto: solicitud.monto,
                moneda,
            },
        })
    }

    pub fn obtener<P: RepositorioPresupuestos>(
        repo: &P,
        id: PresupuestoId,
    ) -> Result<Option<Presupuesto>, ErrorFinanzas> {
        repo.obtener(id)
    }

    pub fn listar<P: RepositorioPresupuestos>(repo: &P) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        repo.listar()
    }

    pub fn listar_por_periodo<P: RepositorioPresupuestos>(
        repo: &P,
        periodo: PeriodoMensual,
    ) -> Result<Vec<Presupuesto>, ErrorFinanzas> {
        repo.listar_por_periodo(periodo)
    }

    pub fn actualizar<P: RepositorioPresupuestos>(
        repo: &mut P,
        id: PresupuestoId,
        nuevo_monto: i64,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        if nuevo_monto <= 0 {
            return Err(ErrorFinanzas::MontoInvalido(nuevo_monto));
        }

        let mut presupuesto = repo
            .obtener(id)?
            .ok_or(ErrorFinanzas::PresupuestoNoEncontrado(id))?;
        presupuesto.monto.monto = nuevo_monto;
        repo.actualizar(presupuesto)
    }

    pub fn eliminar<P: RepositorioPresupuestos>(
        repo: &mut P,
        id: PresupuestoId,
    ) -> Result<Presupuesto, ErrorFinanzas> {
        if repo.obtener(id)?.is_none() {
            return Err(ErrorFinanzas::PresupuestoNoEncontrado(id));
        }
        repo.eliminar(id)
    }

    /// Copia las partidas presupuestadas de `origen` hacia `destino` para `codigo_moneda`.
    /// Si una categoría ya tiene presupuesto definido en `destino`, se conserva sin sobrescribir
    /// para respetar los ajustes manuales hechos por el usuario.
    pub fn copiar_mes<P: RepositorioPresupuestos, M: RepositorioMonedas>(
        repo_presupuestos: &mut P,
        repo_monedas: &M,
        origen: PeriodoMensual,
        destino: PeriodoMensual,
        codigo_moneda: &str,
    ) -> Result<ResultadoCopiaPresupuesto, ErrorFinanzas> {
        if origen == destino {
            return Err(ErrorFinanzas::MismoPeriodoCopia(origen));
        }

        let moneda = repo_monedas
            .obtener(codigo_moneda)?
            .ok_or_else(|| ErrorFinanzas::MonedaNoEncontrada(codigo_moneda.to_string()))?;

        let partidas_origen: Vec<Presupuesto> = repo_presupuestos
            .listar_por_periodo(origen)?
            .into_iter()
            .filter(|p| p.monto.moneda.codigo == moneda.codigo)
            .collect();

        let mut copiados = 0;
        let mut omitidos = 0;

        for partida in partidas_origen {
            if repo_presupuestos
                .obtener_por_clave(destino, partida.categoria_id, &moneda.codigo)?
                .is_some()
            {
                omitidos += 1;
                continue;
            }

            repo_presupuestos.guardar(NuevoPresupuesto {
                periodo: destino,
                categoria_id: partida.categoria_id,
                monto: Dinero {
                    monto: partida.monto.monto,
                    moneda: moneda.clone(),
                },
            })?;
            copiados += 1;
        }

        Ok(ResultadoCopiaPresupuesto { copiados, omitidos })
    }

    /// Calcula la comparativa Real vs Presupuestado de un período y una moneda.
    /// Solo incluye movimientos `Completado` de tipo `Ingreso` o `Gasto`;
    /// excluye `Transferencia` y cuenta los `Pendiente` aparte en `movimientos_pendientes_excluidos`.
    pub fn calcular_resumen_mensual(
        periodo: PeriodoMensual,
        moneda: Moneda,
        categorias: &[Categoria],
        presupuestos: &[Presupuesto],
        movimientos: &[Movimiento],
    ) -> Result<ResumenPresupuestoMensual, ErrorFinanzas> {
        let categorias_por_id: HashMap<CategoriaId, &Categoria> =
            categorias.iter().map(|c| (c.id, c)).collect();

        let mut presupuestos_por_cat: HashMap<CategoriaId, &Presupuesto> = HashMap::new();
        for presupuesto in presupuestos {
            if presupuesto.periodo == periodo && presupuesto.monto.moneda.codigo == moneda.codigo {
                if presupuesto.monto.monto <= 0 {
                    return Err(ErrorFinanzas::MontoInvalido(presupuesto.monto.monto));
                }
                presupuestos_por_cat.insert(presupuesto.categoria_id, presupuesto);
            }
        }

        let mut ingresos = TotalesFlujoPresupuesto::default();
        let mut gastos = TotalesFlujoPresupuesto::default();
        let mut reales_por_cat: HashMap<CategoriaId, i64> = HashMap::new();
        let mut movimientos_pendientes_excluidos = 0usize;

        for movimiento in movimientos {
            if !periodo.contiene_fecha(movimiento.fecha)
                || movimiento.monto.moneda.codigo != moneda.codigo
            {
                continue;
            }

            let flujo = match movimiento.transaccion {
                ClasificacionTransaccion::Ingreso => DireccionFlujo::Entrada,
                ClasificacionTransaccion::Gasto => DireccionFlujo::Salida,
                ClasificacionTransaccion::Transferencia => continue,
            };

            if movimiento.monto.monto <= 0 {
                return Err(ErrorFinanzas::MontoInvalido(movimiento.monto.monto));
            }

            if movimiento.estado != EstadoTransaccion::Completado {
                movimientos_pendientes_excluidos += 1;
                continue;
            }

            let totales = match flujo {
                DireccionFlujo::Entrada => &mut ingresos,
                DireccionFlujo::Salida => &mut gastos,
            };

            acumular_positivo(&mut totales.real, movimiento.monto.monto)?;

            match movimiento.categoria_id {
                Some(cat_id)
                    if categorias_por_id
                        .get(&cat_id)
                        .is_some_and(|c| c.tipo == flujo) =>
                {
                    let acumulado = reales_por_cat.entry(cat_id).or_insert(0);
                    acumular_positivo(acumulado, movimiento.monto.monto)?;
                }
                _ => {
                    acumular_positivo(&mut totales.sin_categoria, movimiento.monto.monto)?;
                }
            }
        }

        let mut partidas = Vec::new();
        for categoria in categorias {
            let presupuesto = presupuestos_por_cat.get(&categoria.id).copied();
            let real = reales_por_cat.get(&categoria.id).copied().unwrap_or(0);

            if presupuesto.is_none() && real == 0 {
                continue;
            }

            let presupuestado = if let Some(partida) = presupuesto {
                match categoria.tipo {
                    DireccionFlujo::Entrada => {
                        acumular_positivo(&mut ingresos.presupuestado, partida.monto.monto)?;
                    }
                    DireccionFlujo::Salida => {
                        acumular_positivo(&mut gastos.presupuestado, partida.monto.monto)?;
                    }
                }
                partida.monto.monto
            } else {
                0
            };

            partidas.push(EstadoPartidaPresupuesto {
                presupuesto_id: presupuesto.map(|p| p.id),
                categoria: categoria.clone(),
                presupuestado,
                real,
            });
        }

        partidas.sort_by(|a, b| {
            (!a.tiene_presupuesto(), a.categoria.nombre.to_lowercase(), a.categoria.id).cmp(&(
                !b.tiene_presupuesto(),
                b.categoria.nombre.to_lowercase(),
                b.categoria.id,
            ))
        });

        Ok(ResumenPresupuestoMensual {
            periodo,
            moneda,
            ingresos,
            gastos,
            partidas,
            movimientos_pendientes_excluidos,
        })
    }
}

fn validar_solicitud<C: RepositorioCategorias, M: RepositorioMonedas>(
    repo_categorias: &C,
    repo_monedas: &M,
    solicitud: &SolicitudPresupuesto,
) -> Result<Moneda, ErrorFinanzas> {
    if solicitud.monto <= 0 {
        return Err(ErrorFinanzas::MontoInvalido(solicitud.monto));
    }

    if !repo_categorias.existe(solicitud.categoria_id)? {
        return Err(ErrorFinanzas::CategoriaNoEncontrada(solicitud.categoria_id));
    }

    repo_monedas
        .obtener(&solicitud.codigo_moneda)?
        .ok_or_else(|| ErrorFinanzas::MonedaNoEncontrada(solicitud.codigo_moneda.clone()))
}
