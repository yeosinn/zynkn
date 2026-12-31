# ZynkN Server — Rust (`Axum`) + `PostgreSQL 17` + `Argon2id` + Landing unificada

Backend oficial de ZynkN junto con la landing (`../website`), todo aislado en Docker sin tocar los puertos `80`, `443` ni `5432` del host.

## Puertos en la VPS (todos solo en `127.0.0.1`)

| Servicio | Puerto loopback en VPS | Dominio Cloudflare |
| :--- | :--- | :--- |
| **`web` (Caddy interno)** | **`127.0.0.1:18421`** (`WEB_PORT`) | **`https://n.zynkapp.es`** (landing `/` + proxy `/v1/*`) |
| **`api` (Axum directo)** | **`127.0.0.1:18420`** (`SYNC_PORT`) | **`https://napi.zynkapp.es`** (API directa) |
| **`db` (PostgreSQL 17)** | *ninguno expuesto* | Solo red interna de Docker |

## Subdominios en Cloudflare Tunnel

- **`n.zynkapp.es`** → `HTTP` → **`http://127.0.0.1:18421`** *(recomendado `127.0.0.1` en vez de `localhost` para evitar IPv6 `::1`)*
- **`napi.zynkapp.es`** → `HTTP` → **`http://127.0.0.1:18420`**

## Despliegue en VPS (`/home/Proyectos/ZynkN`)

```bash
mkdir -p /home/Proyectos
cd /home/Proyectos
git clone https://github.com/yeosinn/zynkn.git ZynkN
cd /home/Proyectos/ZynkN/server
cp .env.example .env
RAND=$(openssl rand -hex 24)
sed -i "s/CAMBIA_ESTA_CONTRASENA_POR_UNA_ALEATORIA_LARGA/${RAND}/" .env
chmod 600 .env
mkdir -p updates
docker compose up -d --build
curl http://127.0.0.1:18420/ready
curl -I http://127.0.0.1:18421/
```

Para actualizar más adelante:
```bash
cd /home/Proyectos/ZynkN && git pull && cd server && docker compose up -d --build
```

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
