<div align="center">
  <img src="docs/assets/zynkn-hero.jpg" alt="ZynkN Banner" width="100%" />

  <br />

  <img src="docs/assets/zynkn-256.png" alt="ZynkN Icon" width="76" />

  <h1>ZynkN</h1>

  <p><strong>Navegador de escritorio nativo en Rust a 120 FPS con Edge WebView2 (Windows), soporte H.264/AAC/Widevine DRM, bajo consumo de RAM, bóveda DPAPI y ZynkN Cloud.</strong></p>

  <p>
    <a href="https://n.zynkapp.es/"><img src="https://img.shields.io/badge/web-n.zynkapp.es-8B7CFF?style=flat-square" alt="Web" /></a>
    <a href="https://github.com/yeosinn/zynkn/releases/latest"><img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square" alt="Platform" /></a>
    <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" />
    <img src="https://img.shields.io/badge/UI-GPUI%200.3%20(D3D11)-8B7CFF?style=flat-square" alt="GPUI" />
    <img src="https://img.shields.io/badge/Engine-WebView2%20%7C%20CEF%20158-22D3EE?style=flat-square" alt="WebView2 | CEF 158" />
    <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-lightgrey?style=flat-square" alt="License" />
  </p>

  <p>
    <a href="https://n.zynkapp.es/">Página oficial</a> •
    <a href="https://github.com/yeosinn/zynkn/releases/latest">Descargar</a> •
    <a href="#características">Características</a> •
    <a href="#seguridad-y-contraseñas">Seguridad y contraseñas</a> •
    <a href="#rendimiento-verificado">Rendimiento</a> •
    <a href="#compilar-desde-código">Compilar</a>
  </p>
</div>

---

## ¿Qué es ZynkN?

**ZynkN** combina una interfaz GPU nativa construida con **`GPUI` (Direct3D 11 a 120 FPS)** con **Microsoft Edge WebView2** por defecto en Windows (**H.264 / AAC para Twitch, X e Instagram, Widevine DRM para Netflix/Spotify, parches automáticos e instalador ligero**), conservando **`cef-backend` (`CEF 158`)** detrás de una feature de Cargo para **Linux** y respaldo.

## Características

| Módulo | Qué incluye |
| :--- | :--- |
| **Motor WebView2 + Respaldo CEF** | Reproducción nativa de Twitch en directo (sin `Error #4000`), Widevine DRM, aceleración GPU por hardware y `cef-backend` disponible para Linux |
| **Onboarding v2 con tráiler** | Asistente cósmico de 5 pasos en el primer inicio con tráiler oficial offline, color de acento, buscador, privacidad y Account Hub en vivo |
| **Ventanas completas (`Ctrl+N` / Tear-off)** | Arrastra cualquier pestaña fuera o pulsa `Ctrl+N` para abrir una **ventana ZynkN completa** compartiendo cookies y logins |
| **Setup oscuro personalizado (Inno 6.7)** | Banners *Midnight Cosmic* HiDPI, registro en *Apps predeterminadas* (`HKCU`, `.html`/`.pdf`), inicio opcional y descarga silenciosa de WebView2 si falta |
| **RAM Budget + Auto Game Mode** | Tope duro en MB (`512–2048 MB`) que suspende/duerme pestañas pesadas y modo juego automático ante apps a pantalla completa (`600 ms` polling) |
| **Audio Ducking + Smart Tab Router** | Atenúa música al `20 %` cuando entra otra pestaña con audio y enruta dominios (`twitch.tv`, `github.com`, bancos) a su Espacio, Glance o Incógnito |
| **Rayos X (A–F) + Ultra-Lite Mode** | Nota de privacidad/coste en vivo en `zynkn://sistema` y recorte de animaciones/autoplay por dominio |
| **Command Palette (`Ctrl+K`) & `Ctrl+F`** | Lanzador flotante universal (pestañas, marcadores, historial, temas y `>comandos`) y búsqueda en página no destructiva con contador `active/total` y `Aa` |
| **Pestañas fijadas + Toast unificado** | Iconos fijos protegidos contra cierre accidental y auto-sleep; notificaciones nativas `ToastPopup` para descargas, capturas, PDF, extensiones y deshacer cierre |
| **Incógnito real (`Ctrl+Shift+N`)** | Espacios **InPrivate** nativos en WebView2 excluidos de sesión, historial y AI Sidecar |
| **`zynkn://sistema` + `Eco Mode` + Snapshots** | Diagnóstico en vivo (*Viva / Suspendida / Dormida / GPU / ProcessFailed*), ahorro agresivo (`TrySuspend` a `15 s`) y sesiones guardadas en 1 clic |
| **Limpieza de datos + Permisos por sitio** | `Ctrl+Shift+Del` (`1 h / 24 h / Todo`) y reglas persistentes por dominio para cámara, micrófono, notificaciones, ubicación y portapapeles |
| **AI Sidecar opcional (`0 MB` en reposo)** | Conecta **Ollama local** o **BYOK** (*Gemini, OpenAI, Anthropic*) con API keys cifradas en `ai_keys.dpapi` (bloqueado en Incógnito) |
| **Captura PNG (`Ctrl+Shift+S`) & PDF (`Ctrl+P`)** | Capturas `CapturePreview` y exportación `PrintToPdf` nativas en WebView2 |
| **Temas Custom JSON + `@connect` XHR** | Editor de paleta en vivo con importar/exportar `.json`, sincronización remota de catálogo `/v1/extensions` y `GM_xmlhttpRequest` limitado por `@connect` |
| **Tienda de Extensiones + `.user.js`** | **20 extensiones en 5 categorías** (`5` preinstaladas + `15` en 1 clic desde `zynkn://tienda`), popups renovados adaptados a los 6 temas, botón **Puzzle** con iconos únicos, limpieza de inútiles y soporte **Userscripts (`.user.js` / `.user.css`)** |
| **6 Paquetes de tema + Zoom + Dock** | *Midnight Cosmic*, *Obsidian OLED*, *Nord Aurora*, *Catppuccin Mocha*, *Daylight (Claro)* y *Cyber Violet*, lupa de zoom (`Ctrl++`/`-`/`0`), dock lateral con gestor propio y cierre real para ahorrar RAM |
| **Privacidad y Red** | Escudo anti-rastreadores, **bloqueo de cookies de terceros**, **Forzar HTTPS**, **DNS sobre HTTPS (DoH)**, **Proxy SOCKS5/HTTP** y detector de **Cloudflare WARP** |
| **Organizador de pestañas** | Agrupar por dominio automáticamente, cerrar duplicadas, dormir inactivas y soltar pestañas sobre carpetas vacías o colapsadas |
| **Nueva `zynkn://inicio` v2** | Reloj en vivo, búsqueda con `@yt`/`@tw`/`@gh`/`@g`/`@p`, accesos directos editables, fondos *Estrellas / Aurora / Minimal* y métricas reales |
| **Importador de navegadores** | Importa marcadores (con carpetas) e historial desde **Chrome, Comet, Edge, Brave, Opera y Firefox**, más `bookmarks.html` y CSV de contraseñas cifrado en `vault.dpapi` |
| **Grupos cápsula & Auto-sleep** | Grupos colapsables con color por espacio, liberación real de pestañas inactivas e indicador de RAM |
| **Pestañas adaptativas & Tear-off** | Arrastra pestañas para reordenar o sácalas fuera de la barra para abrir una ventana ZynkN independiente |
| **Account Hub & Sync** | Inicia sesión o regístrate con tu cuenta de **ZynkN Cloud** (`n.zynkapp.es`) para sincronizar pestañas, espacios y marcadores |
| **Gestor de contraseñas cifrado** | Bóveda local protegida con **Windows DPAPI**, generador CSPRNG de 20 caracteres y auditoría de claves débiles o reutilizadas |
| **Pantalla dividida real** | Dos instancias Chromium 50/50 fusionadas en una sola cápsula con intercambio instantáneo |
| **Buscador elegible** | Elige entre **DuckDuckGo**, **Google**, **Brave**, **Bing**, **Startpage** o **Perplexity** desde Ajustes |
| **Traductor *in-place*** | Traducción directa vía WinHTTP sin bloqueos CSP/CORS, progreso en vivo y auto-traducción por dominio |
| **Tema web Auto / Oscuro / Claro** | Inyección inteligente por pestaña con protección contra doble inversión en imágenes y vídeo |
| **Escudo de privacidad y cosmético** | Bloqueo de rastreadores conocidos (contadores lock-free), reglas cosméticas nativas anti-anuncios/cookies y modo **Forzar HTTPS** |
| **Dock lateral auto-ocultable** | Acceso rápido flotante a Instagram, WhatsApp, Twitch y tus sitios fijados como panel superpuesto |
| **Actualización desde la app** | Descarga verificada por **SHA-256** directamente desde **Ajustes → Actualizaciones** |

## Seguridad y contraseñas

ZynkN protege tus datos en tres capas separadas:

1. **Bóveda local de contraseñas (`vault.dpapi`)**: cifrada en disco con **Windows DPAPI (`CryptProtectData`)** vinculada a tu cuenta de Windows. Nunca se guardan contraseñas web en texto plano. Las claves generadas usan el CSPRNG del sistema operativo (`BCryptGenRandom`).
2. **Cuentas de ZynkN Cloud (`n.zynkapp.es`)**: las contraseñas de cuenta nunca se almacenan en texto plano; se protegen con **Argon2id** en el backend, los tokens de sesión (256 bits) se guardan únicamente como hash SHA-256 con caducidad de 30 días y todas las comunicaciones van por **HTTPS**.
3. **Actualizaciones verificadas**: el actualizador integrado descarga únicamente por HTTPS y comprueba el hash **SHA-256** del instalador frente al manifiesto antes de ejecutarlo.

Consulta [SECURITY.md](SECURITY.md) para reportar vulnerabilidades de forma responsable.

## Rendimiento verificado

Mediciones reales registradas en local (**Windows 11 x64 · RTX 4060 · build `dev` sin optimizar**):

| Métrica | CEF (`v0.1.4`) | WebView2 (`v0.2.0`) |
| :--- | :--- | :--- |
| Arranque hasta primera pestaña | `510 ms` | **`870 ms`** (con Onboarding v2 + tráiler 1080p) |
| RAM privada del proceso UI (`GPUI`) | `42.3 MB` | **`22.5 MB`** |
| Árbol completo inicial (reposo) | `77.1 MB` | **`69.9 MB`** (`~213 MB` decodificando tráiler 1080p) |
| Cierre limpio (`WM_CLOSE`) | `356 ms` (`0` residuales) | **`118 ms`** (`0` residuales) |
| Tamaño del instalador | `171.7 MB` | **`11.9 MB`** (con tráiler 1080p offline) |
| Streaming Twitch / Widevine DRM | No (`Error #4000`) | **Sí (H.264 / AAC / Widevine)** |

## Instalación

Descarga la última versión para Windows 10/11 x64 desde **[GitHub Releases](https://github.com/yeosinn/zynkn/releases/latest)** o desde **[n.zynkapp.es](https://n.zynkapp.es/)**:
- **Instalador (`ZynkN-Setup-v*-win64.exe`)**: instalación por usuario sin permisos de administrador y sin ventana de consola.
- **Portable (`.zip`)**: descomprime y ejecuta `zynkn.exe`.
- Verifica la integridad con `SHA256SUMS.txt`.

> **Code Signing:** Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). *(Solicitud enviada; pendiente de activación para los artefactos de CI).*

## Compilar desde código

### Requisitos (Windows x64)
- Rust (`rustup`, edición 2024)
- Visual Studio Build Tools (MSVC + Windows SDK con `rc.exe`)
- Microsoft Edge WebView2 Runtime (incluido en Windows 11 y Windows 10 actualizado)
- *(Opcional, solo para `--features cef-backend` / Linux)* CMake + Ninja + CEF 158 en `F:\dev\cef` (`CEF_PATH`)

```powershell
# 1. Compilar y ejecutar con WebView2 (por defecto en Windows)
cargo build --bin zynkn
.\target\debug\zynkn.exe

# 2. Compilar con respaldo CEF 158 (opcional)
powershell -ExecutionPolicy Bypass -File .\scripts\dev.ps1 check -p zynkn-engine --no-default-features --features cef-backend

# 3. Generar instalador WebView2, portable ZIP, SHA256SUMS y latest.json
powershell -ExecutionPolicy Bypass -File .\installer\build-release.ps1 -Backend webview2
```

## Extensiones y Userscripts

- **20 extensiones verificadas** en 5 categorías (**`5` preinstaladas** + **`15` en 1 clic** desde **Ajustes → Extensiones → Tienda** o `zynkn://tienda`).
- **Popups adaptados a los 6 temas** (incluido *Daylight*) con sistema de diseño compartido (`_shared/popup.css` + `_shared/popup.js`).
- **Userscripts (`.user.js` / `.user.css`)**: importa scripts por URL o archivo local con shim `GM_addStyle`, `GM_getValue`, `GM_setValue`, `GM_deleteValue` y `GM_xmlhttpRequest` limitado por `@connect`.

```json
{
  "id": "mi-extension",
  "name": "Mi Extensión",
  "version": "1.0.0",
  "author": "TuNombre",
  "description": "Personaliza CSS, JS o un popup interactivo.",
  "matches": ["*://*.youtube.com/*"],
  "css": ["style.css"],
  "js": ["content.js"],
  "popup": "popup.html"
}
```

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Artifacts signed:** Official Windows release builds of `zynkn.exe` and `ZynkN-Setup-v*-win64.exe` built from this repository via GitHub Actions (`.github/workflows/release.yml`). *(SignPath Foundation enrollment submitted and pending approval.)*
- **Team roles:**
  - **Committers and Reviewers:** [`@yeosinn`](https://github.com/yeosinn) (sole maintainer).
  - **Approvers:** [`@yeosinn`](https://github.com/yeosinn) (manual approval required for release signing).
- **Privacy:** This program will not transfer any other information to other networked systems unless specifically requested by the user or the person installing or operating it. See [PRIVACY.md](PRIVACY.md) for full details.

## Documentación

- [Página oficial](https://n.zynkapp.es/)
- [Arquitectura técnica](docs/ARCHITECTURE.md)
- [Sistema de diseño](docs/DESIGN_SYSTEM.md)
- [Hoja de ruta](docs/ROADMAP.md)
- [Contribuir](CONTRIBUTING.md)
- [Privacidad](PRIVACY.md)
- [Seguridad](SECURITY.md)

## Licencia

Distribuido bajo doble licencia **[MIT](LICENSE-MIT)** o **Apache-2.0**.
