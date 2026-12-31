# ZynkN Sync Server (Docker + Cloudflare)

Servidor ligero de sincronización cifrada (E2EE) sin dependencias externas (`node:22-alpine`).
Guarda *blobs* opacos cifrados en el cliente, así que la VPS nunca lee tus pestañas ni marcadores en texto plano.

## Despliegue en tu VPS (`/home/Proyectos/ZynkN`)

```bash
mkdir -p /home/Proyectos/ZynkN
# Sube la carpeta server/ mediante scp o git clone (usa claves SSH ed25519, nunca contraseña en scripts)
cd /home/Proyectos/ZynkN/server
docker compose up -d --build
curl http://127.0.0.1:18420/health
```

## Puertos para Cloudflare

- **Opción recomendada — Cloudflare Tunnel (`cloudflared`):**
  - Public Hostname: `sync.zynkn.<tu-dominio>` (o `zynkn.<tu-dominio>` si es solo API)
  - Service Type: `HTTP`
  - URL: **`http://127.0.0.1:18420`**
  - No hace falta abrir ningún puerto en el firewall del router/VPS.
- **Opción alternativa — Cloudflare DNS Proxy (nube naranja):**
  - Cloudflare solo hace proxy en **`80`** y **`443`**.
  - Pon Nginx/Caddy/Traefik escuchando en `443` con SSL y haz `proxy_pass http://127.0.0.1:18420;`.

## Endpoints
- `GET /health`
- `POST /v1/auth/register` (`{ email, password }`)
- `POST /v1/auth/login` (`{ email, password }`)
- `GET /v1/sync` (`Authorization: Bearer <token>`)
- `PUT /v1/sync` (`Authorization: Bearer <token>`, `{ blob, baseRevision }`)
