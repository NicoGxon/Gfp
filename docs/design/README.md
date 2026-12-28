# Guía de interfaz de GFP

**Objetivo:** que el usuario pueda comprobar una cantidad, identificar su cuenta y anticipar el efecto de una acción sin perder su lugar. Densidad equilibrada, con más espacio para leer saldos y más filas visibles al revisar operaciones.

## Composición

- **Barra de título:** conserva el logo de GFP junto a la versión de la aplicación a la izquierda y muestra el nombre de la base de datos activa centrado (sin extensión `.db`, con tooltip de ruta completa), sin repetir el título largo de la aplicación. Cuando existe una nueva versión oficial, muestra un botón condicional de actualización a la derecha antes de los controles de ventana (en modo compacto de solo icono con tooltip en ventanas estrechas) que descarga, verifica y reinicia GFP. Los controles de ventana usan `Button` estándar (respetan `theme.radius`, temas, tooltips y semántica de peligro al cerrar) y el título de ventana del sistema sigue el formato `GFP · <base>`.
- **Navegación:** un solo control de la barra lateral, arriba a la izquierda en ambos estados. Configuración permanece al pie. No desplazar controles porque cambie su acción.
- **Resumen:** destacar los saldos por moneda, sin sumar monedas diferentes. Debajo, la comparativa del presupuesto mensual vigente (finanzas reales completadas frente a lo presupuestado por moneda, con acceso directo a Presupuesto), indicadores secundarios y actividad reciente. Ofrecer el registro de movimientos cuando ya existen cuentas y el acceso «Invertir» cuando existen cuentas de inversión.
- **Movimientos:** encabezado de tabla fijo, filtros visibles y detalle al pulsar una fila. Priorizar descripción, tipo e importe; las columnas secundarias pueden ocultarse si falta espacio, pero sus datos deben seguir en el detalle.
- **Presupuesto:** planificación mensual independiente por categoría y moneda, con navegación por mes, copia del mes anterior conservando ajustes manuales y desglose en Gastos e Ingresos. Comparar siempre contra movimientos completados (excluyendo transferencias), mostrar categorías con actividad sin presupuesto y «Sin categoría», y acompañar las barras de progreso con porcentaje y texto de estado.
- **Cuentas:** nombre y tipo a la izquierda, saldo y acciones a la derecha. Si el nombre es largo, preservar el espacio del saldo. Las cuentas de inversión incluyen un acceso directo «Invertir» para aportar o retirar fondos.
- **Catálogos:** pestañas con recuentos y una acción de creación que corresponda a la pestaña. Filas compactas con acciones a la derecha.
- **Configuración:** agrupar por finalidad y aplicar y persistir cada cambio al instante, sin botones de Confirmar ni Cancelar (manteniendo el deshacer por página al estado de apertura). La apariencia, los formatos de fecha y número y el nivel de registro surten efecto de inmediato; la moneda predeterminada se usa al crear cuentas; **General → Actualizaciones** permite activar o desactivar la búsqueda al iniciar y comprobar manualmente; la vista inicial, el estado de la barra y la escritura/retención de archivos de registro se aplican al volver a abrir GFP.

## Sistema visual

| Elemento | Regla |
| --- | --- |
| Espaciado | Escala de 4 px a tamaño normal. 8 entre controles relacionados, 12 dentro de filas, 16 entre campos, 24 entre bloques. Usar unidades del tema. |
| Jerarquía | Título `text_2xl` seminegrita; sección `text_base` seminegrita; cuerpo `text_sm`; metadatos `text_xs`. Respetar el tamaño configurado. |
| Importes | Fuente monoespaciada del usuario en listados y saldos. Alinear cifras a la derecha en tablas y campos. Mostrar el código de moneda en el valor o la etiqueta. |
| Superficies | Fondo del tema, borde discreto y `secondary` para destacar saldos o indicar la fila bajo el puntero. Evitar tarjetas anidadas y no repintar `theme.background` sobre `Root`. |
| Transparencia | Opacidad configurable entre 30% y 100% con efecto de fondo opcional (`Ninguno` o `Desenfoque`, sujeto al compositor del sistema). Al 100% la ventana permanece `Opaque` para preservar el renderizado subpíxel; al activar `Desenfoque` con 100% se mantiene la opacidad y se muestra una indicación. Textos y colores semánticos se mantienen opacos; los popovers acompañan la opacidad con un piso mínimo de legibilidad (85%). |
| Bordes | Usar `theme.radius` en controles, `theme.radius_lg` en contenedores y `theme.window_radius` en ventanas, con radios internos concéntricos (`max(0, window_radius − 1 px)`) en `Root`, `TitleBar` y `Sidebar`. Valores en px (control/contenedor/ventana): cuadrado 0/0/0, sutil 4/6/6, estándar 6/8/10 y redondeado 12/16/14. |
| Temas | Catálogo integrado agrupado en Oscuros y Claros (Catppuccin, Gruvbox, Kanagawa, Nord, One, Ayu, Tokyo Night, Dracula, Rosé Pine, Solarized, Everforest, Monokai Pro, Neon y los predeterminados del sistema) más temas JSON del usuario. Definir el set completo de tokens (incluido `chart.5`) y no fijar colores ni fuentes por vista. |
| Semántica | Ingreso: éxito; gasto: peligro; transferencia: información; pendiente: advertencia. Acompañar el color con texto, no usarlo como única señal. |

## Componentes e interacción

Reutilizar `PageHeader`, `StatCard`, `EmptyState`, `RowActions`, `form_field`, `ButtonEtiquetaExt`, `Entrada` y los diálogos de `crates/gfp-ui/src/components/`. Aplicar centrado óptico vertical en botones e inputs de una línea para fuentes con métricas compactas (p. ej. `URW Gothic`).

- Una acción principal por contexto. Recargar, Transferir e Invertir son secundarias en la vista; Transferir y Registrar operación son primarias en sus diálogos. Las cuentas de inversión se gestionan desde «Invertir» (aportar/retirar con cuentas de Banco o Efectivo) y se excluyen de «Transferir». Usar verbos concretos: «Crear cuenta», «Guardar cambios», «Eliminar».
- Mostrar ayudas en acciones de fila que solo tienen icono. Los estados vacíos deben indicar un siguiente paso viable. Explicar requisitos antes de solicitar datos.
- Modales centrados como ventanas nativas (`WindowKind::Dialog`) que heredan la opacidad y el desenfoque de fondo activos. Referencias de ancho: 420 px para catálogos y confirmaciones, 460 para detalles, 520 para cuentas y operaciones, 912 para Configuración. Comprobar el espacio disponible y poder alcanzar las acciones con la fuente grande.
- En los formularios, agrupar campos relacionados en dos columnas con 12 px de separación y 4 px entre etiqueta y control. Reservar todo el ancho para descripciones y errores generales. Usar controles segmentados para tipo y estado, diferenciando semánticamente Gasto (peligro), Ingreso (éxito), Completado (éxito) y Pendiente (advertencia) mediante tinte y borde suave; reservar el acento principal sólido para la acción de confirmación.
- Usar desplegables para cuentas y categorías, con el valor a la izquierda y la flecha a la derecha. Identificar cada cuenta por nombre y moneda, mantener la selección por identificador y limitar las categorías al tipo de movimiento. En creación, iniciar cuentas y categorías vacías con placeholder para exigir selección explícita y evitar registros en cuentas equivocadas (conservando únicamente preselecciones contextuales al editar, pagar una deuda concreta, invertir desde una tarjeta de inversión o asignar una fila de presupuesto).
- La fecha se puede escribir o elegir en el calendario. Abrir el calendario no reemplaza el texto. Validar fecha e importe al pulsar Guardar, sin deshabilitar el botón ni cerrar el formulario si hay errores.
- Etiquetas sobre los campos; Cancelar antes de la acción principal, ambas a la derecha. Un fallo de validación mantiene los datos y el diálogo abierto. En eliminaciones explicar qué se revierte y si afecta a otra cuenta.
- Notificaciones breves centradas arriba. Las confirmaciones que requieren una decisión son modales, no notificaciones.

## Reglas financieras

- La preferencia **General → Formato numérico** rige edición, tablas, saldos, detalles y mensajes de operaciones. Predeterminado nuevo: `10.000.000,50`. Alternativa: `10,000,000.50`. Respetar configuraciones ya guardadas.
- Usar `campo_monto` para dinero, nunca para identificadores ni para el número de decimales de una moneda. Agrupar mientras se escribe, preservar el cursor y permitir fracciones incompletas durante la edición.
- Al guardar, validar separadores, signo permitido, precisión de la moneda y rango. Nunca redondear ni adivinar una convención diferente al pegar. Persistir unidades mínimas enteras.
- Transferencias: «Entre cuentas» en listados, «Movimiento entre cuentas» en detalle. Mostrar el flujo de entrada o salida. No crear categorías artificiales ni sustituir «Sin categoría» en gastos o ingresos sin clasificar.

## Comprobación antes de publicar

1. Ejecutar `cargo test --workspace`. Probar también con una base temporal y dos cuentas de la misma moneda.
2. Alternar la barra sin mover el puntero. Comprobar navegación, foco visible, orden de tabulación y cierre de modales.
3. Escribir `10000000`, insertar y borrar cifras en medio, pegar una cantidad agrupada y otra inválida. Probar saldo inicial negativo, moneda sin decimales y moneda con dos. Guardar y volver a editar.
4. Cambiar separadores, comprobar que el cambio se aplica al instante en las vistas y verificar que se conserva al cerrar el diálogo con Esc y reiniciar GFP.
5. Transferir y comparar las dos filas, sus detalles y los saldos. Comprobar que un ingreso sin categoría mantiene su etiqueta.
6. Definir un presupuesto mensual con categorías de ingreso y gasto, registrar un movimiento completado y otro pendiente, copiar al mes siguiente conservando un ajuste manual y verificar la comparativa en Resumen y Presupuesto.
7. Revisar notificaciones, errores, nombres largos y montos grandes en ventana estrecha y amplia. Probar una muestra de temas oscuros, medios y claros, los cuatro bordes, fuente grande y distintos niveles de opacidad con y sin desenfoque de fondo. No dar por validada la interfaz visual solo porque compile.
