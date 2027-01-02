<div align="center">
  <img src="docs/assets/zynkn-hero.jpg" alt="ZynkN Banner" width="100%" />

  <br />
  <br />

  <img src="docs/assets/zynkn-256.png" alt="ZynkN Icon" width="76" />

  <h1>ZynkN</h1>

  <p>
    <strong>Navegador de escritorio nativo en Rust a 120 FPS.</strong><br />
    UI en GPU con <code>GPUI</code> (Direct3D 11), motor Edge WebView2 en Windows (H.264 / AAC / Widevine DRM),<br />
    defensas de seguridad reales, bajo consumo de memoria y cero telemetría.
  </p>

  <p>
    <a href="https://github.com/yeosinn/zynkn/releases/latest"><img src="https://img.shields.io/github/v/release/yeosinn/zynkn?label=release&color=8B7CFF&style=flat-square" alt="Latest Release" /></a>
    <a href="https://github.com/yeosinn/zynkn/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/yeosinn/zynkn/ci.yml?branch=main&label=CI&style=flat-square" alt="CI Status" /></a>
    <a href="https://n.zynkapp.es/"><img src="https://img.shields.io/badge/web-n.zynkapp.es-22D3EE?style=flat-square" alt="Web" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/Rust-2024-F97316?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" />
    <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-64748B?style=flat-square" alt="License" />
  </p>

  <p>
    <a href="https://github.com/yeosinn/zynkn/releases/latest"><strong>Descargar última versión</strong></a> •
    <a href="https://n.zynkapp.es/">Web oficial</a> •
    <a href="#capturas">Capturas</a> •
    <a href="#por-qué-zynkn">Funciones</a> •
    <a href="#seguridad-y-privacidad">Seguridad</a> •
    <a href="#compilar-desde-código">Compilar</a>
  </p>
</div>

---

## Capturas

<table>
  <tr>
    <td width="50%"><img src="website/assets/shot-vista.jpg" alt="Vista dividida 50/50, Dock lateral y Glance" /><br /><sub><strong>Multitarea flotante:</strong> Split 50/50, Dock lateral y Glance (<code>Alt+Clic</code>)</sub></td>
    <td width="50%"><img src="website/assets/shot-daylight.jpg" alt="Estudio de 6 temas en vivo incluyendo Daylight Claro" /><br /><sub><strong>6 temas en vivo:</strong> Midnight, OLED, Nord, Catppuccin, Cyber y Daylight</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="website/assets/shot-groups.jpg" alt="Grupos cápsula y auto-sleep" /><br /><sub><strong>Grupos cápsula &amp; RAM:</strong> colapsa pestañas para suspender/dormir procesos</sub></td>
    <td width="50%"><img src="website/assets/shot-shield.jpg" alt="Escudo web, Cookies 3P y DoH" /><br /><sub><strong>Escudo y Red:</strong> bloqueador de rastreadores, cookies 3P, DoH y WARP</sub></td>
  </tr>
</table>

---

## ¿Por qué ZynkN?

La mayoría de navegadores ligeros sacrifican compatibilidad o meten otro Chromium entero (Electron) solo para dibujar su interfaz. **ZynkN** dibuja toda la interfaz directamente en GPU con **Rust + GPUI (Direct3D 11, 120 FPS)** y delega únicamente el renderizado web a **Microsoft Edge WebView2** en Windows — manteniendo compatibilidad total con **Twitch, YouTube, Netflix y Spotify**, parches automáticos del motor y un instalador de **~13 MB**.

En Linux y entornos alternativos se mantiene **`cef-backend` (`CEF 158`)** detrás de una feature de Cargo.

### Lo más destacado

- **Rendimiento y ahorro de RAM real**
  - **Auto-sleep + `Eco Mode` + `RAM Budget` (`512–2048 MB`)** con liberación mediante `TrySuspend`.
  - **Auto Game Mode** (`600 ms` polling) y **Audio Ducking** automático (`20 %`) entre pestañas.
  - Desglose de memoria real (`UI` + `WebView2` + heap JS / vídeo activo por pestaña) y diagnóstico en `zynkn://sistema`.
- **Productividad y multitarea**
  - **Command Palette (`Ctrl+K`)**, búsqueda en página **`Ctrl+F`** no destructiva, **pestañas fijadas** y **arrastre/tear-off** a ventanas completas (`Ctrl+N`).
  - **Pantalla dividida 50/50** (3 proporciones), **Dock lateral flotante**, **Glance (`Alt+Clic`)** y **Smart Tab Router**.
  - **Páginas de error y offline propias** con **ilustraciones SVG originales en las esquinas**, **Comet Dodge v2** (`zynkn://juego`), auto-reintento al volver la red, DNS/Timeout/TLS y overlay no destructivo en HTTP `404` / `403` / `5xx`.
  - **Contenedores aislados por Espacio** (`UserDataFolder` independiente con etiquetas personalizables a mano: *trabajo*, *personal*, *gaming*, etc.).
  - **Vistas nativas `zynkn://descargas` y `zynkn://historial` (`Ctrl+H`)**, **Modo Lectura nativo (`Ctrl+Alt+R`)** en Shadow DOM y **código QR 100 % offline** (render GPU + exportación `.svg`).
- **Personalización, medios y utilidades**
  - **Ajustes v2** (sidebar en 5 categorías + buscador instantáneo + banner global de reinicio GPU/DoH/Proxy) y **6 temas en vivo** (incluido **Daylight Claro** en Ajustes, Sistema y popups).
  - **Modo Compacto (`Ctrl+Shift+C`)**, editor JSON de temas y **Onboarding interactivo v4** con tráiler 1080p offline.
  - **Tienda de 20 extensiones** (`5` preinstaladas + `15` en 1 clic) + importador de **Userscripts (`.user.js` / `.user.css`)** con confirmación de `@match`/`@connect`.
  - **Traductor *in-place*** sin bloqueos CSP/CORS, tema web **Auto / Oscuro / Claro**, captura PNG (`Ctrl+Shift+S`), exportación PDF (`Ctrl+P`), gráfica RAM de 60 s, **reporte beta sanitizado** y **AI Sidecar opcional** (`Ollama` o BYOK).
- **Importación y ecosistema**
  - Importa marcadores (con carpetas), historial y contraseñas CSV desde **Chrome, Comet, Edge, Brave, Opera/GX y Firefox**.
  - **ZynkN Cloud (*Account Hub*)** opcional en `n.zynkapp.es` para sincronizar marcadores, espacios y pestañas.

---

## Seguridad y privacidad

ZynkN es **100 % usable sin cuenta** y **no incluye telemetría, anuncios ni venta de datos**.

| Capa | Protección implementada |
| :--- | :--- |
| **Navegación & Red** | Escudo anti-rastreadores y cosmético, **Anti-Phishing local en 3 capas** (lista MIT hash + heurísticas de homógrafos + whitelist explícita), **Forzar HTTPS**, poda activa de **`Set-Cookie` 3P**, **Forgetful Browsing** (lista blanca editable al cerrar), cabecera **`Sec-GPC: 1`**, **DNS sobre HTTPS** (Cloudflare `1.1.1.1` / Seguridad `1.1.1.2`, Quad9, AdGuard) con comprobador + reinicio, Proxy y detector **Cloudflare WARP** |
| **Defensas activas (`v0.6.2+`)** | **IPC Origin Gate** (`args.Source()` estricto para `welcome.html`, `onboarding.html` y extensiones), popup **Info del sitio** con métricas reales por dominio, bloqueo de **dobles extensiones** (`factura.pdf.exe`), alerta **TLS/IDN homógrafos**, protección **SSRF** sin redirecciones en `@connect`, diálogos nativos Win32 (`IFileOpenDialog`), CSP estricta en popups y autoguardado duplicado de WebView2 desactivado |
| **Bóveda v2 (`vault.dpapi`)** | Cifrado **Windows DPAPI (`CryptProtectData`)** + bloqueo opcional con **contraseña maestra PBKDF2-HMAC-SHA256** (auto-bloqueo + borrado del portapapeles en `20 s`), **autocompletado seguro solo en HTTPS exacto**, respaldo `.bak`, protección contra sobrescritura si hay error de descifrado, `zeroize`, generador CSPRNG y auditoría de claves débiles/reutilizadas |
| **ZynkN Cloud (opcional)** | Contraseñas con **Argon2id**, tokens aleatorios de 256 bits guardados como hash **SHA-256** (caducidad 30 días), HTTPS obligatorio, rate-limiting con purga de memoria y CORS fail-closed |
| **Incógnito real (`Ctrl+Shift+N`)** | Espacios **InPrivate** nativos en WebView2 excluidos de sesión, historial, deshacer y AI Sidecar |
| **Actualizaciones** | Descarga HTTPS verificada con **SHA-256** antes de ejecutar el instalador |

Consulta [PRIVACY.md](PRIVACY.md) y [SECURITY.md](SECURITY.md) (reporte privado de vulnerabilidades vía GitHub Security Advisories).

---

## Instalación

Descarga la última versión para **Windows 10/11 x64** desde **[GitHub Releases](https://github.com/yeosinn/zynkn/releases/latest)** o desde **[n.zynkapp.es](https://n.zynkapp.es/)**:

- **`ZynkN-Setup-v*-win64.exe`** — instalador oscuro personalizado (**Inno Setup 6.7**), por usuario sin permisos de administrador, registro opcional en *Apps predeterminadas* (`HKCU`) y descarga silenciosa de WebView2 si falta.
- **`ZynkN-v*-win64-portable.zip`** — descomprime y ejecuta `zynkn.exe`.
- **`SHA256SUMS.txt`** — comprueba la integridad antes de ejecutar.

> **Code Signing:** Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). *(Solicitud enviada; mientras se activa en CI, Windows SmartScreen mostrará aviso — pulsa **Más información → Ejecutar de todas formas**.)*

---

## Atajos principales

| Atajo | Acción |
| :--- | :--- |
| `Ctrl+K` | Command Palette universal |
| `Ctrl+T` / `Ctrl+W` / `Ctrl+Shift+T` | Nueva pestaña / cerrar / reabrir última cerrada |
| `Ctrl+N` / `Ctrl+Shift+N` | Nueva ventana completa / Espacio Incógnito InPrivate |
| `Ctrl+F` | Buscar en la página |
| `Ctrl+Shift+C` | Modo Compacto |
| `Alt+Clic` | Previsualizar enlace en **Glance** |
| `Ctrl+Shift+S` / `Ctrl+P` | Captura PNG / Exportar a PDF |
| `Ctrl+Shift+A` / `Ctrl+Shift+Del` | AI Sidecar / Limpiar datos de navegación |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom por dominio |

---

## Rendimiento medido

Mediciones locales reales (**Windows 11 x64 · RTX 4060**):

| Métrica | CEF (`v0.1.4`) | WebView2 (`v0.6.x`) |
| :--- | :--- | :--- |
| Tamaño del instalador | `171.7 MB` | **`~13.0 MB`** *(con tráiler 1080p offline)* |
| Cierre limpio (`WM_CLOSE`) | `356 ms` | **`91–96 ms`** (`0` residuales, `0` stderr) |
| Twitch en directo / Widevine DRM | No (`Error #4000`) | **Sí (H.264 / AAC / Widevine)** |
| UI en reposo (vs apps Electron) | `42.3 MB` | **`~19–22 MB`** priv *(vs 250–400 MB en Electron)* |

*(En arranque con Onboarding v2 reproduciendo el tráiler 1080p en vídeo, el árbol total incluye la decodificación hardware de WebView2; `WorkingSet` del proceso UI se mantiene en `~68.9 MB` durante esa reproducción.)*

---

## Compilar desde código

**Requisitos (Windows x64):** Rust (`rustup`, edición 2024), Visual Studio Build Tools (MSVC + Windows SDK) y Microsoft Edge WebView2 Runtime. *(Opcional para Linux / `cef-backend`: CMake + Ninja + CEF 158 en `CEF_PATH`.)*

```powershell
# Compilar y ejecutar (WebView2, backend por defecto en Windows)
cargo build --bin zynkn
.\target\debug\zynkn.exe

# Tests del workspace y del servidor de sincronización
cargo test -p zynkn-core -p zynkn-engine --lib
cargo test --manifest-path server/Cargo.toml

# Comprobar respaldo CEF 158
powershell -ExecutionPolicy Bypass -File .\scripts\dev.ps1 check --no-default-features --features cef-backend

# Empaquetar binario release + ZIP portable + instalador Inno Setup + SHA256SUMS + latest.json
powershell -ExecutionPolicy Bypass -File .\installer\build-release.ps1 -Backend webview2
```

---

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Artifacts signed:** Official Windows release builds of `zynkn.exe` and `ZynkN-Setup-v*-win64.exe` built from this repository via GitHub Actions (`.github/workflows/release.yml`). *(SignPath Foundation enrollment submitted and pending approval.)*
- **Team roles:**
  - **Committers and Reviewers:** [`@yeosinn`](https://github.com/yeosinn) (sole maintainer).
  - **Approvers:** [`@yeosinn`](https://github.com/yeosinn) (manual approval required for release signing).
- **Privacy:** This program will not transfer any other information to other networked systems unless specifically requested by the user or the person installing or operating it. See [PRIVACY.md](PRIVACY.md) for full details.

---

## Documentación y licencia

- [Página oficial](https://n.zynkapp.es/) • [Arquitectura](docs/ARCHITECTURE.md) • [Sistema de diseño](docs/DESIGN_SYSTEM.md) • [Hoja de ruta](docs/ROADMAP.md) • [Contribuir](CONTRIBUTING.md) • [Privacidad](PRIVACY.md) • [Seguridad](SECURITY.md)

Distribuido bajo doble licencia **[MIT](LICENSE-MIT)** o **Apache-2.0**.
