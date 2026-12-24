#!/usr/bin/env bash
set -euo pipefail

VERSION=""
TAG=""
REPO=""
TARGET=""
ARCHIVE_PATH=""
SHA256=""
OUTPUT=""
PUBLISHED_AT=""

mostrar_uso() {
    cat <<EOF
Uso: $0 --version <semver> --tag <tag> --repo <owner/repo> --target <triple> \\
        --archive <ruta.tar.gz> --sha256 <hex> --output <latest.json> [--published-at <utc-iso8601>]
EOF
}

requerir_valor() {
    if [ "$1" -lt 2 ]; then
        echo "Error: la opción '$2' requiere un valor" >&2
        mostrar_uso >&2
        exit 2
    fi
}

validar_sin_caracteres_json_inseguros() {
    local nombre="$1"
    local valor="$2"
    if [[ "$valor" == *\"* || "$valor" == *\\* || "$valor" == *$'\n'* || "$valor" == *$'\r'* ]]; then
        echo "Error: el valor de '$nombre' contiene caracteres no permitidos para JSON" >&2
        exit 1
    fi
}

while [ $# -gt 0 ]; do
    case "$1" in
        --version) requerir_valor $# "$1"; VERSION="$2"; shift 2 ;;
        --tag) requerir_valor $# "$1"; TAG="$2"; shift 2 ;;
        --repo) requerir_valor $# "$1"; REPO="$2"; shift 2 ;;
        --target) requerir_valor $# "$1"; TARGET="$2"; shift 2 ;;
        --archive) requerir_valor $# "$1"; ARCHIVE_PATH="$2"; shift 2 ;;
        --sha256) requerir_valor $# "$1"; SHA256="$2"; shift 2 ;;
        --output) requerir_valor $# "$1"; OUTPUT="$2"; shift 2 ;;
        --published-at) requerir_valor $# "$1"; PUBLISHED_AT="$2"; shift 2 ;;
        -h|--help) mostrar_uso; exit 0 ;;
        *) echo "Error: opción desconocida '$1'" >&2; mostrar_uso >&2; exit 2 ;;
    esac
done

for campo in VERSION TAG REPO TARGET ARCHIVE_PATH SHA256 OUTPUT; do
    if [ -z "${!campo}" ]; then
        echo "Error: falta el parámetro requerido para $campo" >&2
        exit 2
    fi
    validar_sin_caracteres_json_inseguros "$campo" "${!campo}"
done

VERSION="${VERSION#v}"
if [ "${TAG#v}" != "$VERSION" ]; then
    echo "Error: el tag '$TAG' no coincide con la versión '$VERSION'" >&2
    exit 1
fi

if [ ! -f "$ARCHIVE_PATH" ]; then
    echo "Error: el archivo '$ARCHIVE_PATH' no existe" >&2
    exit 1
fi

if ! [[ "$SHA256" =~ ^[0-9a-fA-F]{64}$ ]]; then
    echo "Error: suma SHA-256 inválida: '$SHA256'" >&2
    exit 1
fi
SHA256="${SHA256,,}"

if [ -z "$PUBLISHED_AT" ]; then
    PUBLISHED_AT="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
else
    validar_sin_caracteres_json_inseguros "PUBLISHED_AT" "$PUBLISHED_AT"
fi

ARCHIVE_BASENAME="$(basename "$ARCHIVE_PATH")"
validar_sin_caracteres_json_inseguros "ARCHIVE_BASENAME" "$ARCHIVE_BASENAME"

SIZE_BYTES="$(wc -c < "$ARCHIVE_PATH" | tr -d '[:space:]')"
if [ -z "$SIZE_BYTES" ] || [ "$SIZE_BYTES" -le 0 ]; then
    echo "Error: el archivo '$ARCHIVE_PATH' está vacío (0 bytes)" >&2
    exit 1
fi

DOWNLOAD_URL="https://github.com/${REPO}/releases/download/${TAG}/${ARCHIVE_BASENAME}"
NOTES_URL="https://github.com/${REPO}/releases/tag/${TAG}"

mkdir -p "$(dirname "$OUTPUT")"

cat > "$OUTPUT" <<EOF
{
  "schema_version": 1,
  "version": "${VERSION}",
  "tag": "${TAG}",
  "published_at": "${PUBLISHED_AT}",
  "notes_url": "${NOTES_URL}",
  "platforms": {
    "${TARGET}": {
      "archive": "${ARCHIVE_BASENAME}",
      "url": "${DOWNLOAD_URL}",
      "sha256": "${SHA256}",
      "size": ${SIZE_BYTES}
    }
  }
}
EOF

if command -v jq >/dev/null 2>&1; then
    jq empty "$OUTPUT"
elif command -v python3 >/dev/null 2>&1; then
    python3 -m json.tool "$OUTPUT" >/dev/null
fi
