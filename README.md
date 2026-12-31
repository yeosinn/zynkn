<div align="center">
  <img src="docs/assets/zynkn-hero.jpg" alt="ZynkN Banner" width="100%" />

  <br />

  <img src="docs/assets/zynkn-256.png" alt="ZynkN Icon" width="76" />

  <h1>ZynkN</h1>

  <p><strong>Navegador de escritorio nativo en Rust a 120 FPS con Chromium/CEF 158, bajo consumo de RAM, bóveda DPAPI y ZynkN Cloud.</strong></p>

  <p>
    <a href="https://n.zynkapp.es/"><img src="https://img.shields.io/badge/web-n.zynkapp.es-8B7CFF?style=flat-square" alt="Web" /></a>
    <a href="https://github.com/yeosinn/zynkn/releases/latest"><img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square" alt="Platform" /></a>
    <img src="https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" />
    <img src="https://img.shields.io/badge/UI-GPUI%200.3%20(D3D11)-8B7CFF?style=flat-square" alt="GPUI" />
    <img src="https://img.shields.io/badge/Engine-CEF%20158-22D3EE?style=flat-square" alt="CEF 158" />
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

**ZynkN** combina una interfaz GPU nativa construida con **`GPUI` (Direct3D 11 a 120 FPS)** con el motor real **Chromium vía `cef-rs` (`CEF 158`)**. En lugar de cargar una instancia completa de navegador solo para dibujar la barra de pestañas, toda la capa visual se renderiza desde Rust con overlays flotantes nativos y consumo mínimo de memoria.

## Características

| Módulo | Qué incluye |
| :--- | :--- |
| **Grupos cápsula & Auto-sleep** | Grupos colapsables con color por espacio, cierre real del proceso Chromium en pestañas inactivas e indicador de RAM liberada |
| **Pestañas adaptativas & Tear-off** | Arrastra pestañas para reordenar o sácalas fuera de la barra para abrir una ventana ZynkN independiente |
| **Account Hub & Sync** | Inicia sesión o regístrate con tu cuenta de **ZynkN Cloud** (`n.zynkapp.es`) para sincronizar pestañas, espacios y marcadores |
| **Gestor de contraseñas cifrado** | Bóveda local protegida con **Windows DPAPI**, generador CSPRNG de 20 caracteres y auditoría de claves débiles o reutilizadas |
| **Pantalla dividida real** | Dos instancias Chromium 50/50 fusionadas en una sola cápsula con intercambio instantáneo |
| **Buscador elegible** | Elige entre **DuckDuckGo**, **Google**, **Brave**, **Bing**, **Startpage** o **Perplexity** desde Ajustes |
| **Traductor *in-place*** | Traducción directa vía WinHTTP sin bloqueos CSP/CORS, progreso en vivo y auto-traducción por dominio |
| **Tema web Auto / Oscuro / Claro** | Inyección inteligente por pestaña con protección contra doble inversión en imágenes y vídeo |
| **Escudo de privacidad** | Bloqueo de rastreadores conocidos (contadores lock-free) + modo **Forzar HTTPS** |
| **Dock lateral auto-ocultable** | Acceso rápido flotante a Instagram, WhatsApp, Twitch y tus sitios fijados como panel superpuesto |
| **Extensiones Manifest v1** | Sistema local seguro con 3 extensiones incluidas y recarga instantánea desde Ajustes |
| **Actualización desde la app** | Descarga verificada por **SHA-256** directamente desde **Ajustes → Actualizaciones** |

## Seguridad y contraseñas

ZynkN protege tus datos en tres capas separadas:

1. **Bóveda local de contraseñas (`vault.dpapi`)**: cifrada en disco con **Windows DPAPI (`CryptProtectData`)** vinculada a tu cuenta de Windows. Nunca se guardan contraseñas web en texto plano. Las claves generadas usan el CSPRNG del sistema operativo (`BCryptGenRandom`).
2. **Cuentas de ZynkN Cloud (`n.zynkapp.es`)**: las contraseñas de cuenta nunca se almacenan en texto plano; se protegen con **Argon2id** en el backend, los tokens de sesión (256 bits) se guardan únicamente como hash SHA-256 con caducidad de 30 días y todas las comunicaciones van por **HTTPS**.
3. **Actualizaciones verificadas**: el actualizador integrado descarga únicamente por HTTPS y comprueba el hash **SHA-256** del instalador frente al manifiesto antes de ejecutarlo.

Consulta [SECURITY.md](SECURITY.md) para reportar vulnerabilidades de forma responsable.

## Rendimiento verificado

Mediciones reales registradas en local (**Windows 11 x64 · RTX 4060 · build `dev` sin optimizar**):

| Métrica | Resultado |
| :--- | :--- |
| Arranque hasta primera pestaña | **`510 ms`** |
| RAM privada del proceso UI (`GPUI`) | **`42.2 MB`** |
| Árbol completo inicial (página de inicio, 7 procesos) | **`78.0 MB`** |
| Cierre limpio (`WM_CLOSE` → `cef::shutdown()`) | **`359 ms`** (`0` procesos residuales) |

## Instalación

Descarga la última versión para Windows 10/11 x64 desde **[GitHub Releases](https://github.com/yeosinn/zynkn/releases/latest)** o desde **[n.zynkapp.es](https://n.zynkapp.es/)**:
- **Instalador (`ZynkN-Setup-v*-win64.exe`)**: instalación por usuario sin permisos de administrador y sin ventana de consola.
- **Portable (`.zip`)**: descomprime y ejecuta `zynkn.exe`.
- Verifica la integridad con `SHA256SUMS.txt`.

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

# 3. Generar instalador, portable ZIP, SHA256SUMS y latest.json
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

## Documentación

- [Página oficial](https://n.zynkapp.es/)
- [Arquitectura técnica](docs/ARCHITECTURE.md)
- [Sistema de diseño](docs/DESIGN_SYSTEM.md)
- [Hoja de ruta](docs/ROADMAP.md)
- [Contribuir](CONTRIBUTING.md)
- [Seguridad](SECURITY.md)

## Licencia

Distribuido bajo doble licencia **[MIT](LICENSE-MIT)** o **Apache-2.0**.
