#!/usr/bin/env bash
set -euo pipefail

# Despliegue seguro por claves SSH (NUNCA guardes contraseñas en este script).
# Uso:
#   VPS_HOST=moon@<ip-vps> [VPS_DIR=/home/Proyectos/ZynkN] [WITH_CADDY=1] ./deploy.sh

VPS_HOST="${VPS_HOST:-}"
VPS_DIR="${VPS_DIR:-/home/Proyectos/ZynkN}"
WITH_CADDY="${WITH_CADDY:-0}"

if [[ -z "$VPS_HOST" ]]; then
  echo "Uso: VPS_HOST=moon@<ip-vps> [VPS_DIR=/home/Proyectos/ZynkN] [WITH_CADDY=1] ./deploy.sh"
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

echo "[ZynkN] Preparando ${VPS_HOST}:${VPS_DIR}..."
ssh "$VPS_HOST" "mkdir -p '${VPS_DIR}/server/src' '${VPS_DIR}/server/migrations' '${VPS_DIR}/server/updates' '${VPS_DIR}/website'"

echo "[ZynkN] Subiendo API Rust + PostgreSQL 17 + migraciones..."
scp \
  "${SCRIPT_DIR}/Cargo.toml" \
  "${SCRIPT_DIR}/Dockerfile" \
  "${SCRIPT_DIR}/docker-compose.yml" \
  "${SCRIPT_DIR}/.dockerignore" \
  "${SCRIPT_DIR}/.env.example" \
  "${SCRIPT_DIR}/Caddyfile.example" \
  "${VPS_HOST}:${VPS_DIR}/server/"
scp "${SCRIPT_DIR}/src/"*.rs "${VPS_HOST}:${VPS_DIR}/server/src/"
scp "${SCRIPT_DIR}/migrations/"*.sql "${VPS_HOST}:${VPS_DIR}/server/migrations/"

echo "[ZynkN] Subiendo landing page..."
scp -r "${ROOT_DIR}/website/"* "${VPS_HOST}:${VPS_DIR}/website/"

echo "[ZynkN] Comprobando .env y levantando contenedores..."
ssh "$VPS_HOST" "cd '${VPS_DIR}/server' && \
  if [ ! -f .env ]; then \
    RAND=\$(openssl rand -hex 24); \
    sed \"s/CAMBIA_ESTA_CONTRASENA_POR_UNA_ALEATORIA_LARGA/\${RAND}/\" .env.example > .env; \
    chmod 600 .env; \
    echo '[ZynkN] Generado server/.env con contraseña aleatoria segura para PostgreSQL.'; \
  fi && \
  if [ '${WITH_CADDY}' = '1' ]; then \
    docker compose --profile caddy up -d --build; \
  else \
    docker compose up -d --build; \
  fi && \
  sleep 4 && \
  curl -fsS http://127.0.0.1:\${SYNC_PORT:-18420}/ready"
echo ""
echo "[ZynkN] Stack levantado y PostgreSQL conectado."
