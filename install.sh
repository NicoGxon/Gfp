#!/usr/bin/env sh
set -eu

REPO="NicoGxon/Gfp"
ARCHIVE_NAME="gfp-x86_64-unknown-linux-gnu"
VERSION="${GFP_VERSION:-}"
ACTION="install"
FORCE=0

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_DEST="$BIN_DIR/gfp"
ICON_DIR="$DATA_DIR/icons/hicolor"
ICON_DEST="$ICON_DIR/scalable/apps/gfp.svg"
APPS_DIR="$DATA_DIR/applications"
DESKTOP_DEST="$APPS_DIR/gfp.desktop"

mostrar_ayuda() {
    cat <<EOF
Instalador de GFP (Gestor de Finanzas Personales) para Linux x86_64

Uso:
  sh install.sh [opciones]

Opciones:
  --version <tag>   Instala una versión específica (ej. v0.1.0)
  -f, --force       Reinstala aunque la versión solicitada ya esté instalada
  --uninstall       Elimina el binario, el icono y la entrada de escritorio
  -h, --help        Muestra esta ayuda

Variables de entorno opcionales:
  GFP_VERSION       Versión a instalar si no se pasa --version
  XDG_BIN_HOME      Directorio de binarios (por defecto: ~/.local/bin)
  XDG_DATA_HOME     Directorio de datos XDG (por defecto: ~/.local/share)
EOF
}

error() {
    printf 'Error: %s\n' "$1" >&2
    exit 1
}

info() {
    printf '%s\n' "$1"
}

verificar_comando() {
    command -v "$1" >/dev/null 2>&1
}

normalizar_tag() {
    case "$1" in
        v*) printf '%s' "$1" ;;
        *) printf 'v%s' "$1" ;;
    esac
}

obtener_version_instalada() {
    if [ ! -x "$BIN_DEST" ]; then
        return 0
    fi

    salida="$("$BIN_DEST" --version 2>/dev/null || true)"
    ver="$(printf '%s\n' "$salida" | awk 'NR==1 {print $2}')"
    case "$ver" in
        [0-9]*|v[0-9]*)
            normalizar_tag "$ver"
            ;;
    esac
}

obtener_ultima_version() {
    url_latest="https://github.com/$REPO/releases/latest"
    url_final=""

    if verificar_comando curl; then
        url_final="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$url_latest" 2>/dev/null || true)"
    elif verificar_comando wget; then
        url_final="$(wget --spider --max-redirect=5 -S "$url_latest" 2>&1 \
            | awk '/^[[:space:]]*Location:[[:space:]]*/ {loc=$2} END {print loc}' \
            | tr -d '\r' || true)"
    fi

    case "$url_final" in
        */releases/tag/*)
            tag="${url_final##*/releases/tag/}"
            tag="${tag%%\?*}"
            tag="${tag%%#*}"
            printf '%s' "$tag"
            ;;
    esac
}

descargar() {
    url="$1"
    destino="$2"
    if verificar_comando curl; then
        curl -fsSL --retry 3 "$url" -o "$destino"
    elif verificar_comando wget; then
        wget -qO "$destino" "$url"
    else
        error "Se requiere 'curl' o 'wget' para descargar GFP."
    fi
}

refrescar_escritorio() {
    if verificar_comando update-desktop-database && [ -d "$APPS_DIR" ]; then
        update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    fi
    if verificar_comando gtk-update-icon-cache && [ -d "$ICON_DIR" ]; then
        gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
    fi
}

verificar_plataforma() {
    so="$(uname -s)"
    arq="$(uname -m)"

    if [ "$so" != "Linux" ]; then
        error "Este instalador solo soporta Linux (detectado: $so)."
    fi

    case "$arq" in
        x86_64|amd64)
            ;;
        *)
            error "Actualmente solo hay binarios precompilados para Linux x86_64 (detectado: $arq)."
            ;;
    esac
}

desinstalar() {
    rm -f "$BIN_DEST" "$ICON_DEST" "$DESKTOP_DEST"
    refrescar_escritorio

    info "GFP desinstalado:"
    info "  Eliminado: $BIN_DEST"
    info "  Eliminado: $ICON_DEST"
    info "  Eliminado: $DESKTOP_DEST"
    info ""
    info "Tus datos y bases de datos en '$DATA_DIR/gfp' se han conservado."
}

instalar() {
    verificar_plataforma
    verificar_comando tar || error "Se requiere 'tar' para extraer el paquete."

    INSTALLED_TAG="$(obtener_version_instalada)"

    if [ -n "$VERSION" ]; then
        TARGET_TAG="$(normalizar_tag "$VERSION")"
        BASE_URL="https://github.com/$REPO/releases/download/$TARGET_TAG"
    else
        TARGET_TAG="$(obtener_ultima_version)"
        if [ -n "$TARGET_TAG" ]; then
            BASE_URL="https://github.com/$REPO/releases/download/$TARGET_TAG"
        else
            BASE_URL="https://github.com/$REPO/releases/latest/download"
        fi
    fi

    if [ "$FORCE" -eq 0 ] \
        && [ -n "$INSTALLED_TAG" ] \
        && [ -n "$TARGET_TAG" ] \
        && [ "$INSTALLED_TAG" = "$TARGET_TAG" ] \
        && [ -f "$ICON_DEST" ] \
        && [ -f "$DESKTOP_DEST" ]; then
        info "GFP $INSTALLED_TAG ya está instalado y actualizado en $BIN_DEST."
        info "Usa --force si deseas reinstalarlo."
        exit 0
    fi

    if [ -n "$INSTALLED_TAG" ] && [ -n "$TARGET_TAG" ]; then
        if [ "$INSTALLED_TAG" = "$TARGET_TAG" ]; then
            info "Reinstalando GFP ($TARGET_TAG) para Linux x86_64..."
        else
            info "Actualizando GFP de $INSTALLED_TAG a $TARGET_TAG..."
        fi
    elif [ -n "$TARGET_TAG" ]; then
        info "Instalando GFP ($TARGET_TAG) para Linux x86_64..."
    else
        info "Instalando la última versión de GFP para Linux x86_64..."
    fi

    TMP_DIR="$(mktemp -d)"
    BIN_TMP=""
    trap 'rm -rf "$TMP_DIR" "${BIN_TMP:-}"' EXIT INT TERM

    TARBALL="$TMP_DIR/$ARCHIVE_NAME.tar.gz"
    CHECKSUM="$TMP_DIR/$ARCHIVE_NAME.tar.gz.sha256"

    info "Descargando $ARCHIVE_NAME.tar.gz..."
    descargar "$BASE_URL/$ARCHIVE_NAME.tar.gz" "$TARBALL" \
        || error "No se pudo descargar el release desde $BASE_URL/$ARCHIVE_NAME.tar.gz"

    if verificar_comando sha256sum; then
        info "Verificando integridad SHA-256..."
        descargar "$BASE_URL/$ARCHIVE_NAME.tar.gz.sha256" "$CHECKSUM" \
            || error "No se pudo descargar el archivo de verificación SHA-256."
        (cd "$TMP_DIR" && sha256sum -c "$ARCHIVE_NAME.tar.gz.sha256" >/dev/null) \
            || error "La verificación SHA-256 falló. Instalación cancelada."
    fi

    tar -xzf "$TARBALL" -C "$TMP_DIR"

    ORIGEN="$TMP_DIR/$ARCHIVE_NAME"
    [ -f "$ORIGEN/gfp" ] || error "El paquete descargado no contiene el binario 'gfp'."

    mkdir -p "$BIN_DIR" "$ICON_DIR/scalable/apps" "$APPS_DIR"

    # Reemplazo atómico en el mismo sistema de archivos para evitar fallos si GFP está abierto.
    BIN_TMP="$BIN_DIR/.gfp.tmp.$$"
    install -m 755 "$ORIGEN/gfp" "$BIN_TMP"
    mv -f "$BIN_TMP" "$BIN_DEST"
    BIN_TMP=""

    if [ -f "$ORIGEN/assets/desktop/gfp.svg" ]; then
        install -m 644 "$ORIGEN/assets/desktop/gfp.svg" "$ICON_DEST"
    fi

    if [ -f "$ORIGEN/assets/desktop/gfp.desktop.in" ]; then
        BIN_ESCAPED="$(printf '%s' "$BIN_DEST" | sed 's/[&|\\]/\\&/g')"
        sed "s|@EXEC@|$BIN_ESCAPED|g" "$ORIGEN/assets/desktop/gfp.desktop.in" > "$DESKTOP_DEST"
        chmod 644 "$DESKTOP_DEST"
    fi

    refrescar_escritorio

    VERSION_FINAL="$(obtener_version_instalada)"
    info ""
    if [ -n "$INSTALLED_TAG" ] && [ -n "$VERSION_FINAL" ] && [ "$INSTALLED_TAG" != "$VERSION_FINAL" ]; then
        info "GFP actualizado correctamente ($INSTALLED_TAG -> $VERSION_FINAL):"
    elif [ -n "$VERSION_FINAL" ]; then
        info "GFP $VERSION_FINAL instalado correctamente:"
    else
        info "GFP instalado correctamente:"
    fi
    info "  Binario: $BIN_DEST"
    info "  Icono:   $ICON_DEST"
    info "  Entrada: $DESKTOP_DEST"

    case ":$PATH:" in
        *":$BIN_DIR:"*)
            info ""
            info "Puedes abrirlo desde el menú de aplicaciones o ejecutando: gfp"
            ;;
        *)
            info ""
            info "Aviso: '$BIN_DIR' no está en tu PATH actual."
            info "Añade esta línea a tu ~/.bashrc o ~/.zshrc para ejecutar 'gfp' desde la terminal:"
            info "  export PATH=\"$BIN_DIR:\$PATH\""
            info "También puedes abrir GFP directamente desde el menú de aplicaciones."
            ;;
    esac
}

while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            [ $# -ge 2 ] || error "La opción --version requiere un valor (ej. --version v0.1.0)."
            VERSION="$2"
            shift 2
            ;;
        --version=*)
            VERSION="${1#--version=}"
            shift
            ;;
        -f|--force)
            FORCE=1
            shift
            ;;
        --uninstall)
            ACTION="uninstall"
            shift
            ;;
        -h|--help)
            mostrar_ayuda
            exit 0
            ;;
        *)
            error "Opción desconocida: $1 (usa --help para ver las opciones)"
            ;;
    esac
done

if [ "$ACTION" = "uninstall" ]; then
    desinstalar
else
    instalar
fi
