<div align="center">
  <img src="assets/logos/gfp-firma-verde-marfil-simbolo.svg" alt="Logo de GFP" width="84" />
  <h1>GFP — Gestor de Finanzas Personales</h1>
  <p>Aplicación de escritorio rápida, local y privada para gestionar tus finanzas personales, construida en <strong>Rust</strong> con <strong>GPUI</strong> y <strong>SQLite</strong>.</p>

  <p>
    <a href="https://github.com/NicoGxon/Gfp/releases/latest">
      <img src="https://img.shields.io/github/v/release/NicoGxon/Gfp?label=release" alt="Última versión" />
    </a>
    <a href="https://github.com/NicoGxon/Gfp/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/NicoGxon/Gfp/ci.yml?label=CI" alt="Estado de CI" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/licencia-MIT-green.svg" alt="Licencia MIT" />
    </a>
    <img src="https://img.shields.io/badge/plataforma-Linux%20x86__64-blue.svg" alt="Linux x86_64" />
  </p>
</div>

---

## Características

- **100% local y privado:** todos tus datos viven en bases de datos **SQLite** en tu equipo, sin servidores externos ni suscripciones.
- **Resumen claro por moneda:** saldos agrupados por moneda (sin mezclar divisas), comparativa del presupuesto mensual vigente, indicadores clave y actividad reciente.
- **Movimientos, transferencias y deudas:** registro de ingresos, gastos y transferencias entre cuentas de la misma moneda, estados *completado* y *pendiente*, seguimiento de deudas/cuotas y filtros por categoría y rango de fechas.
- **Presupuesto mensual:** planificación por categoría y moneda separada en Gastos e Ingresos, navegación entre meses, copia del mes anterior conservando ajustes manuales y progreso real frente a movimientos completados.
- **Cuentas y catálogos:** soporte para cuentas de efectivo, banco, tarjeta de crédito e inversión; monedas con precisión decimal configurable y categorías personalizadas.
- **Múltiples bases de datos:** crea, renombra, respalda o alterna entre distintas bases de datos `.db` desde la propia aplicación (por ejemplo, personal, hogar o negocio).
- **Actualizaciones integradas:** detección automática de nuevas versiones desde GitHub Releases (`latest.json`), verificación de integridad `SHA-256` y `--version`, reemplazo atómico del binario y reinicio automático conservando tus datos y tu base activa.
- **Apariencia personalizable:** catálogo integrado de temas claros y oscuros (Catppuccin, Gruvbox, Kanagawa, Nord, One, Ayu, Tokyo Night, Dracula, Rosé Pine, Solarized, Everforest, Monokai, Neon y temas del sistema), temas JSON propios del usuario, 4 estilos de bordes, escala de fuente, formato de fecha y formato numérico (`10.000.000,50` o `10,000,000.50`).

---

## Instalación (Linux x86_64)

### Instalación rápida desde GitHub Releases (recomendada)

No necesitas tener Rust instalado. Ejecuta en tu terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/NicoGxon/Gfp/main/install.sh | sh
```

El instalador descarga la última versión oficial, verifica su suma `SHA-256` e instala:

- **Binario:** `~/.local/bin/gfp`
- **Icono:** `~/.local/share/icons/hicolor/scalable/apps/gfp.svg`
- **Acceso directo:** `~/.local/share/applications/gfp.desktop`

> **Nota:** si `~/.local/bin` no está en tu `PATH`, el instalador te indicará la línea a añadir a `~/.bashrc` o `~/.zshrc`. También podrás abrir GFP directamente desde el menú de aplicaciones.

#### Instalar una versión específica

```sh
curl -fsSL https://raw.githubusercontent.com/NicoGxon/Gfp/main/install.sh | sh -s -- --version v0.1.1
```

#### Actualizar o desinstalar

**Desde la propia aplicación (recomendado):** al abrir GFP se consulta en segundo plano (en modo solo lectura y únicamente por HTTPS oficial) si existe una versión más reciente en GitHub Releases mediante el manifiesto estático `latest.json`. Cuando hay una actualización disponible, aparece el botón **«Actualizar a vX.Y.Z»** en la barra de título: al pulsarlo, GFP descarga el paquete oficial, verifica su suma `SHA-256` y `--version`, reemplaza de forma atómica el binario (y el icono/entrada `.desktop` si ya existían, sin tocar tus bases de datos) y se reinicia automáticamente reabriendo tu base activa. Puedes activar o desactivar la búsqueda al inicio y comprobar manualmente desde **Configuración → General → Actualizaciones**.

**Desde la terminal:** también puedes volver a ejecutar el comando de instalación rápida. El script compara la versión instalada (`gfp --version`) con el último Release en GitHub, evita descargar de nuevo si ya estás al día y reemplaza el binario de forma atómica sin tocar tus bases de datos. Si deseas forzar la reinstalación, pasa `--force`:

```sh
curl -fsSL https://raw.githubusercontent.com/NicoGxon/Gfp/main/install.sh | sh -s -- --force
```

Para desinstalar el binario y la entrada de escritorio (conservando tus bases de datos y configuración en `~/.local/share/gfp`):

```sh
curl -fsSL https://raw.githubusercontent.com/NicoGxon/Gfp/main/install.sh | sh -s -- --uninstall
```

### Descarga manual

También puedes descargar el paquete `gfp-x86_64-unknown-linux-gnu.tar.gz`, su archivo `.sha256` y el manifiesto `latest.json` directamente desde la página de [Releases](https://github.com/NicoGxon/Gfp/releases/latest).

### Requisitos de ejecución en Linux

- Arquitectura **x86_64** con **glibc >= 2.39** (Ubuntu 24.04+, Fedora 40+, Debian 13+, Arch Linux o equivalentes).
- Entorno gráfico **Wayland** o **X11** con soporte **Vulkan** (drivers Mesa o GPU propietarios).

---

## Uso y configuración

Una vez instalado, abre **GFP** desde el menú de aplicaciones o desde la terminal:

```sh
# Abrir la última base de datos activa (o databases/principal.db por defecto)
gfp

# Abrir una base de datos específica
gfp /ruta/a/mi-base.db

# Consultar la versión instalada o la ayuda CLI
gfp --version
gfp --help
```

### Ubicación de archivos

En producción, GFP guarda todos sus archivos en `${XDG_DATA_HOME:-~/.local/share}/gfp/`:

```text
~/.local/share/gfp/
├── config.toml          # Preferencias de apariencia, formatos, actualizaciones y registro
├── databases/
│   └── principal.db     # Bases de datos SQLite gestionadas por GFP
├── logs/
│   └── gfp.log.*        # Registros rotados diariamente con retención configurable
└── themes/
    └── *.json           # Temas JSON personalizados añadidos por el usuario
```

En modo desarrollo (`cargo run`), el directorio raíz por defecto es `./.gfp-dev/` para no tocar tus datos reales.

### Variables de entorno útiles

| Variable | Descripción |
| --- | --- |
| `GFP_DATA_DIR` | Sobrescribe el directorio raíz donde GFP guarda `config.toml`, `databases/`, `logs/` y `themes/`. |
| `GFP_LOG` / `RUST_LOG` | Sobrescribe el nivel o filtro de registro (por ejemplo, `GFP_LOG=debug gfp`). |
| `GFP_NO_UPDATE_CHECK` | Desactiva la comprobación automática de actualizaciones al iniciar (`1`, `true` o `yes`). |
| `GFP_UPDATE_MANIFEST_URL` | Sobrescribe la URL de `latest.json` (`https://...` o `http://127.0.0.1:...` / `http://localhost:...` para pruebas locales; también habilita la búsqueda automática en compilaciones `debug`). |
| `WAYLAND_DISPLAY=''` | Fuerza el modo X11 en sesiones Wayland si necesitas depurar el backend gráfico. |

---

## Compilar desde el código fuente

### 1. Instalar requisitos previos

- **Rust `>= 1.88`** (edición 2024) vía [rustup](https://rustup.rs/).
- Dependencias de sistema para GPUI:

**Ubuntu / Debian:**

```sh
sudo apt update
sudo apt install -y \
  build-essential pkg-config \
  libfontconfig1-dev libfreetype-dev \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev \
  libx11-dev libxcb1-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb-render0-dev
```

**Fedora:**

```sh
sudo dnf install -y \
  gcc gcc-c++ pkg-config \
  fontconfig-devel freetype-devel \
  libxkbcommon-devel libxkbcommon-x11-devel \
  wayland-devel vulkan-loader-devel \
  libX11-devel libxcb-devel
```

**Arch Linux:**

```sh
sudo pacman -S --needed \
  base-devel pkgconf \
  fontconfig freetype2 \
  libxkbcommon libxkbcommon-x11 \
  wayland vulkan-icd-loader \
  libx11 libxcb
```

### 2. Clonar e instalar

```sh
git clone https://github.com/NicoGxon/Gfp.git
cd Gfp
./scripts/instalar-escritorio.sh
```

También puedes ejecutar en modo desarrollo o correr la suite de pruebas:

```sh
cargo run
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

---

## Licencia

Distribuido bajo la licencia **MIT**. Consulta el archivo [LICENSE](LICENSE) para más detalles.
