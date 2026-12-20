# Historial de cambios

Todos los cambios relevantes de **GFP** se documentan en este archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto sigue [Versionado Semántico](https://semver.org/lang/es/).

## [0.1.0] - 2026-12-20

### Añadido

- Primera versión estable de escritorio para Linux (`x86_64`) construida con Rust, GPUI y SQLite local.
- **Resumen:** saldos por moneda, comparativa del presupuesto mensual vigente, indicadores secundarios y actividad reciente.
- **Movimientos y transferencias:** ingresos, gastos, transferencias entre cuentas de la misma moneda, estados completado/pendiente, deudas/cuotas y filtros por categoría y rango de fechas.
- **Presupuesto mensual:** planificación por categoría y moneda en Gastos e Ingresos con copia del mes anterior conservando ajustes manuales.
- **Cuentas y catálogos:** cuentas de efectivo, banco, tarjeta de crédito e inversión; monedas con decimales configurables y categorías.
- **Múltiples bases de datos SQLite:** creación, cambio, renombrado, respaldo y apertura por argumento CLI (`gfp [ruta.db]`, `--version`, `--help`).
- **Configuración y apariencia:** 17 paquetes de temas integrados (claros y oscuros) más temas JSON personalizados, 4 estilos de bordes, tamaño de fuente, fuentes del sistema, formatos de fecha/número y registro diario con retención configurable.
- **Distribución e instalación:** workflows de GitHub Actions para CI y Releases, instalador remoto `install.sh` con verificación SHA-256, detección de versión para actualizaciones (`--force`, `--version`, `--uninstall`), reemplazo atómico del binario e integración de escritorio Linux (`.desktop` + icono SVG).
