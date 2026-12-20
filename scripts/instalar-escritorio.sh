#!/usr/bin/env bash
set -euo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PERFIL="release"
BUILD_ARGS=(--release)
DESINSTALAR=false

for arg in "$@"; do
    case "$arg" in
        --debug)
            PERFIL="debug"
            BUILD_ARGS=()
            ;;
        --uninstall)
            DESINSTALAR=true
            ;;
        -h|--help)
            echo "Uso: $0 [--debug | --uninstall]"
            exit 0
            ;;
        *)
            echo "Uso: $0 [--debug | --uninstall]" >&2
            exit 1
            ;;
    esac
done

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_DEST="$BIN_DIR/gfp"
ICON_DIR="$DATA_DIR/icons/hicolor"
ICON_DEST="$ICON_DIR/scalable/apps/gfp.svg"
APPS_DIR="$DATA_DIR/applications"
DESKTOP_DEST="$APPS_DIR/gfp.desktop"

if [ "$DESINSTALAR" = true ]; then
    rm -f "$BIN_DEST" "$ICON_DEST" "$DESKTOP_DEST"
    if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$APPS_DIR" ]; then
        update-desktop-database "$APPS_DIR"
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d "$ICON_DIR" ]; then
        gtk-update-icon-cache -f -t "$ICON_DIR"
    fi
    echo "Desinstalado:"
    echo "  Binario: $BIN_DEST"
    echo "  Icono:   $ICON_DEST"
    echo "  Entrada: $DESKTOP_DEST"
    echo "Tus datos en '$DATA_DIR/gfp' se han conservado."
    exit 0
fi

cargo build "${BUILD_ARGS[@]}" --locked --manifest-path "$RAIZ/Cargo.toml"

mkdir -p "$BIN_DIR"
BIN_TMP="$BIN_DIR/.gfp.tmp.$$"
trap 'rm -f "$BIN_TMP"' EXIT INT TERM
install -Dm755 "$RAIZ/target/$PERFIL/gfp" "$BIN_TMP"
mv -f "$BIN_TMP" "$BIN_DEST"

install -Dm644 "$RAIZ/assets/desktop/gfp.svg" "$ICON_DEST"

mkdir -p "$APPS_DIR"
PLANTILLA="$(<"$RAIZ/assets/desktop/gfp.desktop.in")"
printf '%s\n' "${PLANTILLA//@EXEC@/$BIN_DEST}" > "$DESKTOP_DEST"
chmod 644 "$DESKTOP_DEST"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR"
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$ICON_DIR"
fi

echo "Instalado:"
echo "  Binario: $BIN_DEST"
echo "  Icono:   $ICON_DEST"
echo "  Entrada: $DESKTOP_DEST"
