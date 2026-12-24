#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 1 ] || [ $# -gt 2 ]; then
    echo "Uso: $0 <version> [ruta_changelog]" >&2
    exit 2
fi

VERSION="${1#v}"
CHANGELOG="${2:-CHANGELOG.md}"

if [ ! -f "$CHANGELOG" ]; then
    exit 0
fi

awk -v ver="$VERSION" '
    BEGIN { dentro = 0 }
    /^## \[/ {
        if (dentro) exit
        prefijo = "## [" ver "]"
        if (substr($0, 1, length(prefijo)) == prefijo) {
            dentro = 1
            next
        }
    }
    dentro { lineas[++n] = $0 }
    END {
        inicio = 1
        while (inicio <= n && lineas[inicio] ~ /^[[:space:]]*$/) inicio++
        fin = n
        while (fin >= inicio && lineas[fin] ~ /^[[:space:]]*$/) fin--
        for (i = inicio; i <= fin; i++) print lineas[i]
    }
' "$CHANGELOG"
