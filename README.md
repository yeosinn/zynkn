<div align="center">
  <img src="docs/assets/zynkn-hero.jpg" alt="ZynkN Banner" width="100%" />

  <br />

  <img src="docs/assets/zynkn-256.png" alt="ZynkN Icon" width="76" />

  <h1>ZynkN</h1>

  <p><strong>Navegador de escritorio nativo en Rust a 120 FPS con Chromium/CEF 158, bajo consumo de RAM y backend propio E2EE.</strong></p>

  <p>
    <a href="https://github.com/yeosinn/zynkn/releases"><img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square" alt="Platform" /></a>
    <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" />
    <img src="https://img.shields.io/badge/UI-GPUI%200.3%20(D3D11)-8B7CFF?style=flat-square" alt="GPUI" />
    <img src="https://img.shields.io/badge/Engine-CEF%20158-22D3EE?style=flat-square" alt="CEF 158" />
    <img src="https://img.shields.io/badge/Server-Axum%20%2B%20PostgreSQL%2017-34D399?style=flat-square" alt="Server Stack" />
    <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-lightgrey?style=flat-square" alt="License" />
  </p>

  <p>
    <a href="#características">Características</a> •
    <a href="#rendimiento-verificado">Rendimiento</a> •
    <a href="#compilar-desde-código">Compilar</a> •
    <a href="#extensiones-manifest-v1">Extensiones</a> •
    <a href="#servidor-vps-axum--postgresql-17">Servidor VPS</a> •
    <a href="website/index.html">Landing Web</a>
  </p>
</div>

---

## ¿Qué es ZynkN?

**ZynkN** combina una interfaz GPU nativa construida con **`GPUI` (Direct3D 11 a 120 FPS)** con el motor real **Chromium vía `cef-rs` (`CEF 158`)**. En lugar de cargar una instancia completa de navegador solo para dibujar la barra de pestañas, toda la capa visual se renderiza desde Rust con overlays flotantes nativos y consumo mínimo de memoria.

## Características

| Módulo | Qué incluye |
| :--- | :--- |
| **Grupos cápsula & Auto-sleep** | Grupos colapsables con color por espacio, cierre real del proceso Chromium en pestañas inactivas e indicador de RAM liberada |
| **Pestañas adaptativas & Drag** | Se reducen suavemente hasta `58 px` antes de activar scroll horizontal; arrastrar fuera separa a una ventana nueva |
| **Pantalla dividida real** | Dos instancias Chromium 50/50 fusionadas en una sola cápsula con intercambio instantáneo |
| **Overlays GPU nativos** | Sugerencias, Vista previa con miniatura y RAM, Control multimedia, Marcadores con carpetas, Monitor de RAM, Descargas y Menú contextual sin mover la web |
| **Traductor *in-place*** | Traducción directa vía WinHTTP sin bloqueos CSP/CORS, progreso en vivo, restauración a original y auto-traducción por dominio |
| **Tema web Auto / Oscuro / Claro** | Inyección inteligente por pestaña con protección contra doble inversión en imágenes y vídeo |
| **Escudo de privacidad** | Bloqueo de rastreadores conocidos (contadores lock-free) + modo **Forzar HTTPS** |
| **Dock lateral auto-ocultable** | Acceso rápido flotante a Instagram, WhatsApp, Twitch y tus sitios fijados como panel superpuesto |
| **Extensiones Manifest v1** | Sistema local seguro con 3 extensiones de ejemplo incluidas y recarga instantánea desde Ajustes |
| **Persistencia completa** | Sesión atómica (`session.json`), cookies persistentes, historial, descargas, favoritos y configuración |

## Rendimiento verificado

Mediciones reales registradas en local (**Windows 11 x64 · RTX 4060 · build `dev` sin optimizar**):

| Métrica | Resultado |
| :--- | :--- |
| Arranque hasta primera pestaña | **`479 ms`** |
| RAM privada del proceso UI (`GPUI`) | **`42.8 MB`** |
| Árbol completo inicial (página de inicio, 7 procesos) | **`78.5 MB`** |
| Cierre limpio (`WM_CLOSE` → `cef::shutdown()`) | **`179 ms`** (`0` procesos residuales) |

## Arquitectura

```mermaid
flowchart LR
    UI["zynkn-ui (GPUI · Direct3D 11 · 120 FPS)"] --> Core["zynkn-core (Estado · Grupos · Espacios)"]
    UI --> Eng["zynkn-engine (CEF 158 · Shield · Traductor · Extensiones)"]
    UI --> Store["zynkn-storage (Historial · Sesión)"]
    Eng --> Web["Chromium Child HWNDs"]
    UI -.->|HTTPS / E2EE| API["server/ (Axum 0.8 + Argon2id)"]
    API --> DB["PostgreSQL 17"]
```

## Compilar desde código

### Requisitos (Windows x64)
- Rust (`rustup`, edición 2024)
- Visual Studio Build Tools (MSVC + Windows SDK con `rc.exe`) + CMake + Ninja
- CEF 158 extraído en `F:\dev\cef` (`CEF_PATH`)

```powershell
# 1. Comprobar entorno
powershell -ExecutionPolicy Bypass -File .\scripts\check-env.ps1

# 2. Compilar y ejecutar en dev
powershell -ExecutionPolicy Bypass -File .\scripts\dev.ps1 build --bin zynkn
.\target\debug\zynkn.exe

# 3. Generar paquete portable, SHA256SUMS, latest.json e instalador (.exe con Inno Setup 6)
powershell -ExecutionPolicy Bypass -File .\installer\build-release.ps1
```

## Extensiones (Manifest v1)

Crea una carpeta dentro de `.zynkn-profile/extensions/` con un `manifest.json` y pulsa **Recargar** en **Ajustes → Extensiones**:

```json
{
  "id": "mi-extension",
  "name": "Mi Extensión",
  "version": "1.0.0",
  "author": "TuNombre",
  "description": "Personaliza CSS o JS en sitios coincidentes.",
  "matches": ["*://*.youtube.com/*"],
  "css": ["style.css"],
  "js": ["content.js"]
}
```

## Servidor VPS (`Axum` + `PostgreSQL 17`)

En [`server/`](server/README.md) tienes el backend completo en **Rust + Axum 0.8 + SQLx + PostgreSQL 17 + Argon2id** listo para Docker Compose, Cloudflare Tunnel o Caddy (sirviendo también la landing [`website/`](website/index.html)):

```bash
# Despliegue seguro por claves SSH (puerto loopback 127.0.0.1:18420)
VPS_HOST=usuario@ip-vps ./server/deploy.sh

# Incluir Caddy para servir website/ + HTTPS en 80/443
VPS_HOST=usuario@ip-vps WITH_CADDY=1 ./server/deploy.sh
```

## Documentación

- [Arquitectura técnica](docs/ARCHITECTURE.md)
- [Sistema de diseño](docs/DESIGN_SYSTEM.md)
- [Hoja de ruta](docs/ROADMAP.md)
- [Servidor Sync & Updates](server/README.md)
- [Contribuir](CONTRIBUTING.md)
- [Seguridad](SECURITY.md)

## Licencia

Distribuido bajo doble licencia **[MIT](LICENSE-MIT)** o **Apache-2.0**.
