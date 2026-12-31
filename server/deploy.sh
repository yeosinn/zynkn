#!/usr/bin/env bash
set -euo pipefail

# Despliegue seguro por claves SSH (NUNCA guardes contraseñas en este script).
# Uso:
#   VPS_HOST=usuario@ip-vps VPS_DIR=/home/Proyectos/ZynkN ./deploy.sh

VPS_HOST="${VPS_HOST:-}"
VPS_DIR="${VPS_DIR:-/home/Proyectos/ZynkN}"

if [[ -z "$VPS_HOST" ]]; then
  echo "Uso: VPS_HOST=moon@<ip-vps> [VPS_DIR=/home/Proyectos/ZynkN] ./deploy.sh"
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "[ZynkN] Preparando directorio remoto en ${VPS_HOST}:${VPS_DIR}/server..."
ssh "$VPS_HOST" "mkdir -p '${VPS_DIR}/server/updates'"

echo "[ZynkN] Subiendo archivos del servidor..."
scp \
  "${SCRIPT_DIR}/server.mjs" \
  "${SCRIPT_DIR}/Dockerfile" \
  "${SCRIPT_DIR}/docker-compose.yml" \
  "${SCRIPT_DIR}/.dockerignore" \
  "${SCRIPT_DIR}/.env.example" \
  "${SCRIPT_DIR}/Caddyfile.example" \
  "${VPS_HOST}:${VPS_DIR}/server/"

echo "[ZynkN] Levantando contenedor Docker..."
ssh "$VPS_HOST" "cd '${VPS_DIR}/server' && docker compose up -d --build && sleep 2 && curl -fsS http://127.0.0.1:\${SYNC_PORT:-18420}/health"
echo ""
echo "[ZynkN] Listo."
