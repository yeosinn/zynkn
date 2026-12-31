# Hoja de ruta — ZynkN

> Objetivo: evitar el síndrome del "proyecto infinito" cerrando cada hito con algo **usable, medible y divertido de probar**.

---

## Hito 0 — Cimientos y Spike `GPUI` ↔ `cef-rs` *(~1 semana)*

**Entregables:**
- Entorno verificado en `F:\ZynkN` (discos NTFS, `CEF_PATH` en `F:`, MSVC, CMake, Rust).
- Cargo Workspace creado (`zynkn-core`, `zynkn-engine`, `zynkn-storage`, `zynkn-ai`, `zynkn-agent`, `zynkn-ui`).
- Ventana `GPUI` abriendo una web real a través de `WebSurface` (empezando con ventana hija nativa en Windows).
- Benchmark básico registrado: tiempo de arranque, RAM base (UI + CEF) y fluidez de scroll/redimensionado.

**Criterio de éxito:**
- Navegar a una web moderna (ej. YouTube / GitHub / docs) desde el binario en `F:\ZynkN`, con entrada de teclado/ratón/DPI funcionando y métricas reales anotadas.

**Resultado verificado (31/12/2026 — build `dev` en Windows):**
- **Toolchain:** `rustc 1.101.0`, `gpui 0.3.0` (`gpui_platform_windows` + `Direct3D 11.1`), `cef 158.1.1+158.0.7` (`RuntimeStyle::ALLOY`).
- **GPU detectada:** `NVIDIA GeForce RTX 4060`.
- **Espacio en `F:`:** `F:\dev\cef` = `606.8 MB`, `F:\ZynkN\target` = `5.4 GB` (`dev` con símbolos).
- **Arranque hasta 1.ª pestaña (`https://www.rust-lang.org/`):** **`582 ms`**.
- **RAM inicial (al crear 1.ª pestaña):** UI+Browser **`143.5 MB`**, árbol completo **`368.0 MB`**.
- **RAM tras cargar la página (6 s):** UI+Browser **`156.7 MB`**, árbol completo **`462.1 MB`** (`7` procesos: browser+ui, gpu, 2 utility, 3 renderer).

**Riesgo principal y mitigación:**
- Conflictos de compilación/enlazado de `cef-rs` o *z-order* con GPUI → aislar todo en `zynkn-engine` detrás de `WebSurface` antes de construir features encima.

---

## Hito 1 — Navegador diario mínimo + Animaciones clave *(~2–4 semanas)*

**Entregables:**
- Barra de pestañas (vertical/horizontal), navegación atrás/adelante/recarga, omnibox básica, atajos esenciales.
- **Grupos de pestañas animados** (crear, arrastrar, reordenar, colapsar/expandir con *spring*, colores/iconos).
- **Workspaces básicos** con persistencia de sesión en `SQLite`.
- **`Tab Sleeping`** manual y automático por grupo colapsado / inactividad (con restauración de URL/posición y métricas de RAM).
- **`adblock-rust`** integrado en la capa de red con contador de bloqueos.
- Historial y marcadores con búsqueda rápida **`SQLite` + `FTS5`**.
- **Command Palette (`Ctrl+K`)** inicial (URL, pestañas, historial, comandos).

**Criterio de éxito:**
- Poder usar `ZynkN` como navegador secundario diario con 20+ pestañas agrupadas, animaciones cortas y suaves, *Tab Sleeping* reduciendo RAM de forma medible y ads bloqueados.

---

## Hito 2 — Overlay GPU (OSR) + Sidecar + IA Híbrida *(~2–4 semanas)*

**Entregables:**
- Salto de `WebSurface` a **OSR con textura compartida GPU** (DXGI en Windows) para soportar overlays animados (*Ctrl+K*, *Peek*, menús) encima de la web sin glitches.
- **Split View** (2 paneles, extensible a 4) y **Peek (`Shift+Click`)**.
- **Extractor de contexto eficiente** (Accessibility Tree + Markdown limpio + screenshot selectivo).
- **`zynkn-ai`:** router híbrido con:
  - proveedores cloud BYOK (Gemini, Anthropic, OpenAI) con claves en el keyring del SO,
  - backend local opcional bajo demanda (`llama.cpp` / Ollama + `ort` ONNX) con *auto-unload* tras inactividad.
- **Sidecar contextual** con `@tab`, `@grupo:Nombre`, respuestas en streaming y citas clicables.
- **Auto-agrupado por IA** con vista previa y deshacer.
- **Búsqueda semántica local** en historial (índice vectorial + exclusiones/incógnito).

**Criterio de éxito:**
- Resumir y comparar un grupo de 5–8 pestañas con citas reales sin enviar HTML crudo, y que `Ctrl+K` / *Peek* floten suavemente encima de vídeo/WebGL.

---

## Hito 3 — Modo Agente seguro tipo Comet *(~3–5 semanas)*

**Entregables:**
- Loop agéntico en `zynkn-agent` conectado vía **CDP** (navegar, clicar, escribir, extraer tablas/datos entre pestañas).
- **Halo/resaltado animado** sobre el elemento inspeccionado/objetivo en la página.
- **Capa de seguridad completa:**
  - separación estricta de contenido web no confiable (defensa anti *prompt injection*),
  - permisos por dominio (permitir / preguntar / bloquear),
  - **confirmación humana (HITL)** obligatoria para pagos, logins, envíos y descargas,
  - log de auditoría local inspeccionable.
- Tarjeta viva de grupo + exportación de grupo a nota/tabla Markdown local.

**Criterio de éxito:**
- Completar tareas multi-paso (investigación comparativa, navegación guiada, rellenado borrador) con pausa/aprobación fiable antes de cualquier acción sensible.

---

## Hito 4 — Multi-SO y pulido flagship *(continuo)*

**Entregables:**
- **macOS** (Metal + `IOSurface` + Keychain + Vibrancy) y **Linux** (`wgpu`/Vulkan + X11/Wayland + `DMA-BUF` + Secret Service) con CI/CD en GitHub Actions.
- **Integración MCP** (cliente + servidor local opt-in con permisos).
- **Reader Mode**, **Picture-in-Picture** persistente entre Workspaces, **Modo Zen** completo y opción *Reducir movimiento*.
- Optimización continua de arranque en frío, memoria en reposo y fluidez 120 FPS.
- Evaluación a futuro: decidir si mantener `cef-rs` o escalar a fork de Chromium según necesidad real de Chrome Web Store / Widevine DRM / sync.
