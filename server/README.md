# ZynkN Server — Rust (`Axum`) + `PostgreSQL 17` + `Argon2id`

Backend oficial de ZynkN para sincronización cifrada extremo a extremo (E2EE), registro de sesiones por dispositivo, manifiesto de actualizaciones y catálogo de extensiones.

## Stack

- **API:** Rust 2024 + **Axum 0.8** + **Tokio** + **Tower-HTTP** (logs JSON, límites de cuerpo, cabeceras de seguridad, rate-limiting por IP)
- **Base de datos:** **PostgreSQL 17** (`postgres:17-alpine`) vía **SQLx** con migraciones SQL automáticas al arrancar (`users`, `sessions`, `sync_revisions`, `extensions_registry`, `audit_events`)
- **Criptografía de cuentas:** **Argon2id** + tokens aleatorios de 256 bits almacenados solo como hash **SHA-256** con expiración de 30 días
- **Proxy / TLS:** **Cloudflare Tunnel** (`cloudflared`) o perfil opcional **`caddy`** (`Caddy 2`) sirviendo también la landing `../website`

## Despliegue rápido en VPS (`/home/Proyectos/ZynkN`)

> Usa **claves SSH (`ed25519`)** y cambia cualquier contraseña expuesta en texto plano.

```bash
# Opción A: solo API + PostgreSQL 17 (recomendado con Cloudflare Tunnel)
VPS_HOST=moon@<ip-vps> ./deploy.sh

# Opción B: API + PostgreSQL 17 + Caddy sirviendo la landing y HTTPS en 80/443
VPS_HOST=moon@<ip-vps> WITH_CADDY=1 ./deploy.sh
```

`deploy.sh` genera automáticamente `server/.env` con contraseña aleatoria de PostgreSQL si no existe, construye la imagen multi-stage (`~30 MB`), levanta la DB en red interna aislada y verifica `/ready`.

## Puertos para Cloudflare

| Opción | Hostname público | Destino | Puertos abiertos en VPS |
| :--- | :--- | :--- | :--- |
| **Cloudflare Tunnel (recomendado)** | `sync.<tu-dominio>` | `http://127.0.0.1:18420` | Ninguno |
| **Cloudflare DNS Proxy (nube naranja)** | `zynkn.<tu-dominio>` + `sync.zynkn.<tu-dominio>` | Caddy (`WITH_CADDY=1`) | `80` / `443` |

## Endpoints

| Método | Ruta | Descripción |
| :--- | :--- | :--- |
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
