# ZynkN Server — Rust (`Axum`) + `PostgreSQL 17` + `Argon2id` + Landing unificada

Backend oficial de ZynkN junto con la landing (`../website`), todo aislado en Docker sin tocar los puertos `80`, `443` ni `5432` del host.

## Puertos en la VPS (todos solo en `127.0.0.1`)

| Servicio | Puerto loopback en VPS | Uso |
| :--- | :--- | :--- |
| **`web` (Caddy interno)** | **`127.0.0.1:18421`** (`WEB_PORT`) | **Landing `/` + API `/v1/*`, `/health`, `/ready` en un solo dominio** |
| **`api` (Axum directo)** | `127.0.0.1:18420` (`SYNC_PORT`) | Opcional, por si quieres apuntar un subdominio solo para la API |
| **`db` (PostgreSQL 17)** | *ninguno expuesto* | Solo accesible en la red interna de Docker |

## Subdominio recomendado en Cloudflare

**No hace falta crear dos subdominios.** Con uno solo (por ejemplo **`n.zynkapp.es`**) tienes landing, API, manifiesto de actualizaciones y catálogo de extensiones sin problemas de CORS:

- **Cloudflare Tunnel (`cloudflared`):**
  - Public Hostname: **`n.zynkapp.es`**
  - Service Type: **`HTTP`**
  - URL: **`http://127.0.0.1:18421`**
- *(Alternativa opcional)* Si prefieres separar, añade `apizynkn.zynkapp.es` → `http://127.0.0.1:18420` y `n.zynkapp.es` → `http://127.0.0.1:18421`.
- Si usas tu Nginx/Caddy principal en `443` (nube naranja), copia el bloque de [Caddyfile.example](Caddyfile.example) apuntando a `127.0.0.1:18421`.

## Despliegue rápido en VPS (`/home/Proyectos/ZynkN`)

> Usa **claves SSH (`ed25519`)** y cambia cualquier contraseña expuesta en texto plano.

```bash
VPS_HOST=moon@<ip-vps> ./server/deploy.sh
```

`deploy.sh` genera automáticamente `server/.env` con contraseña aleatoria de PostgreSQL si no existe, construye la API multi-stage, levanta `db` + `api` + `web` y comprueba `http://127.0.0.1:18421/ready`.

## Endpoints

| Método | Ruta | Descripción |
| :--- | :--- | :--- |
| `GET` | `/` | Landing page (`website/`) |
| `GET` | `/health` | Estado del servicio, stack y uptime |
| `GET` | `/ready` | Verifica conexión real a PostgreSQL |
| `GET` | `/v1/updates/latest.json` | Manifiesto de última versión (`./updates/latest.json`) |
| `GET` | `/v1/extensions` | Catálogo de extensiones Manifest v1 |
| `POST` | `/v1/auth/register` | Crea cuenta + primera sesión (`email`, `password`, `device_name?`) |
| `POST` | `/v1/auth/login` | Inicia sesión con Argon2id (`device_name?`) |
| `POST` | `/v1/auth/logout` | Revoca la sesión activa |
| `GET` | `/v1/auth/me` | Perfil y metadatos de revisión |
| `GET` | `/v1/auth/sessions` | Dispositivos con sesión activa |
| `DELETE` | `/v1/account` | Borra cuenta y todos sus datos (cascade) |
| `GET` | `/v1/sync` | Descarga el blob cifrado actual |
| `PUT` | `/v1/sync` | Guarda blob cifrado (`baseRevision` → `409` si hay conflicto) |

## Tests locales (sin necesitar Docker)

```powershell
cargo test --manifest-path F:\ZynkN\server\Cargo.toml
```
