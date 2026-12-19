use super::{agrupar, escala};
use gfp_config::FormatoNumero;
use gfp_dominio::entidades::{Categoria, CategoriaId, DireccionFlujo, GastoPorCategoria};

fn gasto(id: i64, monto: i64) -> GastoPorCategoria {
    GastoPorCategoria {
        categoria: (id != 0).then(|| Categoria {
            id: CategoriaId(id),
            nombre: format!("Categoría {id}"),
            tipo: DireccionFlujo::Salida,
        }),
        monto,
    }
}

#[test]
fn dona_conserva_total_y_separa_sin_categoria_de_otros() {
    let gastos = (0..8).map(|i| gasto(i, 10 - i)).collect::<Vec<_>>();
    let grupos = agrupar(&gastos);
    assert_eq!(grupos.len(), 7);
    assert_eq!(grupos[0], ("Categoría 1", 9));
    assert_eq!(grupos[4], ("Categoría 5", 5));
    assert_eq!(grupos[5], ("Otros", 7));
    assert_eq!(grupos[6], ("Sin categoría", 10));
    assert_eq!(grupos.iter().map(|(_, importe)| importe).sum::<i64>(), 52);
    assert_eq!(agrupar(&[gasto(0, 10)]), [("Sin categoría", 10)]);
    assert!(agrupar(&[]).is_empty());
}

#[test]
fn escala_usa_la_unidad_monetaria_y_el_separador_configurado() {
    let coma = FormatoNumero::ComaDecimal;
    assert_eq!(escala(1_200_000, 0, coma), "1,2 M");
    assert_eq!(escala(1_200_000, 2, coma), "12 mil");
    assert_eq!(escala(1, 2, FormatoNumero::PuntoDecimal), "0.01");
}

#[cfg(debug_assertions)]
#[gpui_kit::test]
fn graficos_adaptables_comparten_escala_y_responden_a_meses_vacios(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gfp_dominio::entidades::{Moneda, NaiveDate, PeriodoMensual, ResumenFinanciero};
    use gfp_dominio::servicios::resumen_servicio::ServicioResumen;
    use gpui_kit::component::v_flex;
    use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, Window, px, size};

    struct Vista(ResumenFinanciero);
    impl Render for Vista {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            v_flex()
                .w_full()
                .child(super::render(&self.0, FormatoNumero::ComaDecimal, cx))
        }
    }

    let fecha = NaiveDate::from_ymd_opt(2026, 1, 3).unwrap();
    let moneda = Moneda {
        codigo: "COP".into(),
        decimales: 0,
    };
    let mut resumen = ServicioResumen::calcular(
        PeriodoMensual::desde_fecha(fecha),
        fecha,
        moneda,
        &[],
        &[],
        &[],
    )
    .unwrap();
    resumen.historico[0].ingresos = 200;
    resumen.historico[5].gastos = 100;
    resumen.gastos_por_categoria = (0..8).map(|i| gasto(i, 16 - i)).collect();
    cx.update(gpui_kit::init);
    let (vista, cx) = cx.add_window_view(|_, _| Vista(resumen));
    for (ancho, rem) in [(867., 18.), (1098., 18.), (640., 18.), (500., 24.)] {
        cx.simulate_resize(size(px(ancho), px(1400.)));
        cx.update(|window, cx| {
            window.set_rem_size(px(rem));
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let barras = cx.debug_bounds("Ingresos y gastos").unwrap();
        let categorias = cx.debug_bounds("Gastos por categoría").unwrap();
        let dona = cx.debug_bounds("resumen-dona").unwrap();
        let leyenda = cx.debug_bounds("leyenda-gastos").unwrap();
        assert!(dona.right() <= categorias.right() && leyenda.right() <= categorias.right());
        assert!(dona.bottom() <= categorias.bottom() && leyenda.bottom() <= categorias.bottom());
        assert!(dona.right() <= leyenda.left() || dona.bottom() <= leyenda.top());
        if ancho / rem >= 47. {
            assert!(barras.right() <= categorias.left());
            let proporcion = f32::from(barras.size.width) / f32::from(categorias.size.width);
            assert!(
                (proporcion - 2.0).abs() < 0.05,
                "se esperaba proporción ~2:1 entre barras y dona, obtenido {proporcion}"
            );
        } else {
            assert!(barras.bottom() <= categorias.top());
        }
        let ingresos = cx.debug_bounds("barra-ingresos-0").unwrap();
        let gastos = cx.debug_bounds("barra-gastos-5").unwrap();
        assert_eq!(ingresos.size.height, px(10. * rem));
        assert_eq!(gastos.size.height, px(5. * rem));
        assert_eq!(ingresos.bottom(), gastos.bottom());
        assert_eq!(
            cx.debug_bounds("barra-ingresos-3").unwrap().size.height,
            px(0.)
        );
        assert!(gastos.right() <= barras.right() && gastos.bottom() <= barras.bottom());
    }
    // Mes con solo gastos pendientes: la dona sigue visible aunque el gasto completado sea 0.
    vista.update(cx, |v, cx| {
        v.0.historico[5].gastos = 0;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("resumen-dona").is_some());
    vista.update(cx, |v, cx| {
        v.0.gastos_por_categoria.clear();
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("resumen-dona").is_none());
    assert!(cx.debug_bounds("resumen-mes-0").is_some());
    vista.update(cx, |v, cx| {
        v.0.historico[0].ingresos = 0;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("resumen-mes-0").is_none());
}
