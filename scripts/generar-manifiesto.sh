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

while [ $# -gt 0 ]; do
    case "$1" in
        --version) VERSION="$2"; shift 2 ;;
        --tag) TAG="$2"; shift 2 ;;
        --repo) REPO="$2"; shift 2 ;;
        --target) TARGET="$2"; shift 2 ;;
        --archive) ARCHIVE_PATH="$2"; shift 2 ;;
        --sha256) SHA256="$2"; shift 2 ;;
        --output) OUTPUT="$2"; shift 2 ;;
        --published-at) PUBLISHED_AT="$2"; shift 2 ;;
        -h|--help) mostrar_uso; exit 0 ;;
        *) echo "Error: opción desconocida '$1'" >&2; mostrar_uso >&2; exit 2 ;;
    esac
done

for campo in VERSION TAG REPO TARGET ARCHIVE_PATH SHA256 OUTPUT; do
    if [ -z "${!campo}" ]; then
        echo "Error: falta el parámetro requerido para $campo" >&2
        exit 2
    fi
done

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
fi

ARCHIVE_BASENAME="$(basename "$ARCHIVE_PATH")"
SIZE_BYTES="$(wc -c < "$ARCHIVE_PATH" | tr -d '[:space:]')"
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
