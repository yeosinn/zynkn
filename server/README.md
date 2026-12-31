# ZynkN Sync & Updates Server (Docker + Cloudflare)

Servidor ligero de sincronización cifrada (E2EE) y manifiesto de actualizaciones sin dependencias externas (`node:22-alpine`).
Guarda *blobs* opacos cifrados en el cliente, así que la VPS nunca lee tus pestañas ni marcadores en texto plano.

## Características
- **E2EE opaco** con control de versiones (`baseRevision` → `409 revision_conflict`) y hash `sha256`.
- **Seguridad:** `scryptSync` + `timingSafeEqual`, sesiones con expiración de 30 días, revocación en `/v1/auth/logout`, borrado de cuenta `DELETE /v1/account`, rate-limiting por IP en `/v1/auth/*`, cabeceras de seguridad (`nosniff`, `DENY`, `no-referrer`), contenedor `read_only` + `no-new-privileges` + límite de `256 MB` RAM.
- **Actualizaciones:** sirve `./updates/latest.json` (generado por `installer/build-release.ps1`) en `GET /v1/updates/latest.json`.

## Despliegue en tu VPS (`/home/Proyectos/ZynkN`)

> **Seguridad:** usa **claves SSH (`ed25519`)** y rota cualquier contraseña que se haya compartido en texto plano.

```bash
# Desde Git Bash / WSL / Linux (con tu clave SSH configurada)
mkdir -p server/updates
VPS_HOST=moon@<ip-vps> ./deploy.sh
```

O manualmente en la VPS:

```bash
mkdir -p /home/Proyectos/ZynkN/server/updates
cd /home/Proyectos/ZynkN/server
cp -n .env.example .env
docker compose up -d --build
curl http://127.0.0.1:18420/health
```

## Puertos para Cloudflare

- **Opción recomendada — Cloudflare Tunnel (`cloudflared`):**
  - Public Hostname: `sync.<tu-dominio>` (o `zynkn.<tu-dominio>`)
  - Service Type: `HTTP`
  - URL: **`http://127.0.0.1:18420`**
  - No hace falta abrir puertos en el firewall de la VPS.
- **Opción alternativa — Cloudflare DNS Proxy (nube naranja):**
  - Cloudflare solo proxya **`80`** y **`443`**.
  - Usa `Caddyfile.example` (o Nginx/Traefik) escuchando en `443` y reenviando a **`127.0.0.1:18420`**.

## Endpoints
- `GET /health`
- `GET /v1/updates/latest.json`
- `POST /v1/auth/register` (`{ email, password }`)
- `POST /v1/auth/login` (`{ email, password }`)
- `POST /v1/auth/logout` (`Authorization: Bearer <token>`)
- `GET /v1/auth/me` (`Authorization: Bearer <token>`)
- `DELETE /v1/account` (`Authorization: Bearer <token>`)
- `GET /v1/sync` (`Authorization: Bearer <token>`)
- `PUT /v1/sync` (`Authorization: Bearer <token>`, `{ blob, baseRevision }`)

## Tests locales
```powershell
node --test F:\ZynkN\server\server.test.mjs
```

## Publicar una actualización
Copia el archivo `dist\latest.json` generado por `installer\build-release.ps1` a `/home/Proyectos/ZynkN/server/updates/latest.json` (el contenedor lo lee en vivo sin reiniciar).
