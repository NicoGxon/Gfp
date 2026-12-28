# Historial de cambios

Todos los cambios relevantes de **GFP** se documentan en este archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto sigue [Versionado Semántico](https://semver.org/lang/es/).

## [0.2.2] - 2026-12-28

### Añadido

- **Semántica visual en formularios:** diferenciación mediante colores semánticos en los controles segmentados de flujo (Ingreso en éxito, Gasto en peligro) y estado de movimiento (Completado en éxito, Pendiente en advertencia), reservando el acento primario para la acción de confirmación.
- **Selección explícita en creación de operaciones y presupuestos:** los formularios de nuevo movimiento, transferencia, operación de inversión y presupuesto inician con cuenta y categoría vacías (con placeholders claros) para evitar registros accidentales, preservando las preselecciones contextuales (edición, pago de deuda, inversión desde tarjeta o asignación desde presupuesto).
- **Estilo de bordes aplicado a ventanas:** los estilos de bordes (`Cuadrado`, `Sutil`, `Estándar`, `Redondeado`) ahora sincronizan `window_radius` tanto en la ventana principal como en las ventanas modales nativas, con radios internos concéntricos (`max(0, window_radius − 1 px)`) en `Root`, `TitleBar` y `Sidebar`.

### Corregido

- **Contraste y translucidez en temas claros y oscuros:** descomposición diferencial de alfa mínimo para superficies, bordes internos, botones `outline`, inputs y carriles de scrollbar en ventanas translúcidas, evitando la doble composición sobre `Root` y preservando los acentos en todos los temas embebidos; los menús desplegables y popovers siguen la opacidad con un piso mínimo de legibilidad del 85% y `window_border` escala con la opacidad activa.
- **Esquinas concéntricas y centrado óptico en inputs:** nuevo plugin `EsquinasVentanaConcentricas` en `Root` que evita rendijas en esquinas redondeadas con decoraciones de cliente, y nuevo componente `Entrada` que centra ópticamente el texto de una línea y compensa sus sufijos (como el selector de fecha) según las métricas reales de la fuente UI.

### Cambiado

- Refactorización modular de `apariencia` (`transparencia.rs`, `bordes.rs`, `fuentes.rs`), controles reutilizables (`Entrada`, `ButtonEtiquetaExt`, `toggle_semantico`, `selector_flujo`), helpers de formularios (`CamposOperacion`, `campo_cuenta_con_saldo`) y utilidades de pruebas, junto con actualización de la guía de diseño.

## [0.2.1] - 2026-12-26

### Añadido

- **Transparencia y desenfoque de fondo:** nuevas preferencias `opacidad` (30–100%) y `efecto_fondo` (`ninguno` / `desenfoque`) en `config.toml` retrocompatibles, con escalado por capas de las superficies del tema para evitar doble composición sobre `Root`, aplicación en caliente de `WindowBackgroundAppearance` y nueva sección **Transparencia** en **Configuración → Apariencia** con control deslizante en vivo e indicación cuando la opacidad está al 100%.
- **Ventanas modales nativas (`WindowKind::Dialog`):** migración de Configuración, formularios, detalle de movimiento y confirmaciones a ventanas modales nativas que heredan la opacidad y el desenfoque del compositor, con control de concurrencia por grupo (evitando duplicados y permitiendo coexistencia entre Configuración y diálogos operativos) y cierre ordenado al cerrar la ventana principal.

### Cambiado

- Refactorización del subsistema de modales (`components/dialogs/`), controles de apariencia en Configuración y tipos numéricos acotados en `gfp-config`, eliminando fondos duplicados sobre `Root`, mutaciones en `Render::render` y recálculos redundantes de métricas de fuente y fondo de ventana durante el arrastre de opacidad.

## [0.2.0] - 2026-12-24

### Añadido

- **Actualizaciones integradas en la aplicación:** nuevo crate `gfp-updater` que consulta el manifiesto estático `latest.json` en GitHub Releases (en modo solo lectura y solo por HTTPS oficial), verifica integridad `SHA-256` y `--version`, protege contra duplicados y límites de descompresión en `.tar.gz`, reemplaza de forma atómica el binario y los recursos de escritorio existentes (`.svg` y `.desktop`) y reinicia GFP automáticamente conservando tu base activa.
- **Controles de actualización en la interfaz:** botón condicional **«Actualizar a vX.Y.Z»** en la barra de título (con modo compacto en ventanas estrechas) y controles en **Configuración → General → Actualizaciones** para activar o desactivar la búsqueda al iniciar y comprobar manualmente.
- **Persistencia de preferencias de actualización:** nueva sección `[actualizaciones]` retrocompatible en `config.toml` junto con el struct `Preferencias` y escritura atómica endurecida (`create_new` + `sync_all` + limpieza RAII).
- **CI/CD y publicación de releases:** acción compuesta `.github/actions/setup-gpui-linux`, `clippy -D warnings`, generación automática de `latest.json`, notas desde `CHANGELOG.md`, smoke test del tarball empaquetado, modo `dry-run` y atestación de procedencia SLSA.

### Cambiado

- Desacoplamiento de `ActualizadorApp` con backend inyectable, preservación del estado previo ante errores de red en búsquedas manuales, diferenciación clara del estado HTTP 404 cuando aún no existe `latest.json` y manejo consistente de argumentos de reinicio ante rutas relativas o cambio de base en sesión.
- Documentación actualizada en `README.md`, guía de diseño y ayuda CLI (`--help`).

## [0.1.1] - 2026-12-21

### Añadido

- **Inversiones:** flujo dedicado «Invertir» en Resumen, Movimientos y tarjetas de Cuentas para aportar y retirar fondos entre cuentas operativas (Banco o Efectivo) y cuentas de inversión, excluyendo las cuentas de inversión de transferencias generales y pagos de deuda.

### Corregido

- **Botones:** centrado vertical óptico del texto de los botones calculado a partir de las métricas reales (`ascent`, `descent` y `cap_height`) de la fuente de interfaz activa, alineando etiquetas e iconos en fuentes como `URW Gothic` sin alterar fuentes modernas.
- **Acción de inversión:** disponibilidad precalculada en `AppStore`, manejo consistente del cambio de moneda y estado deshabilitado con explicación clara cuando faltan cuentas compatibles.

### Cambiado

- Refactorización de predicados en `TipoCuenta` y de los formularios de movimientos/inversiones para compartir helpers y reducir asignaciones, junto con nueva cobertura de pruebas de interfaz y dominio.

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
