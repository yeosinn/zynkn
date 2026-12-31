# Arquitectura técnica — ZynkN

## 1. Visión y principios

1. **Un solo motor web:** la UI del navegador (pestañas, grupos, omnibox, Command Palette, Sidecar) corre de forma 100% nativa en GPU con **`GPUI`**, evitando levantar un segundo runtime Electron/WebView.
2. **Bajo consumo de RAM real:** el ahorro grande viene de:
   - no duplicar runtimes de UI,
   - *Tab Sleeping* agresivo por pestaña/grupo/workspace,
   - bloqueo temprano en red con `adblock-rust` antes de descargar/ejecutar scripts,
   - carga *lazy* de modelos locales de IA (descarga automática tras inactividad).
3. **Desacoplamiento estricto por crates:** la UI, el motor web, el almacenamiento y el agente se comunican mediante traits e IPC bien definidos.
4. **Seguridad agéntica desde el día 1:** todo contenido proveniente de páginas web se trata como entrada **no confiable**.
5. **Multiplataforma desde el diseño:** Windows, macOS y Linux (`x86_64` y `ARM64`), abstrayendo dependencias del SO en capas finas.

---

## 2. Diagrama de capas

```text
┌───────────────────────────────────────────────────────────────────┐
│  zynkn-ui (GPUI — 120 FPS nativo en DX11 / Metal / wgpu)          │
│  Pestañas · Grupos · Workspaces · Split View · Peek · Ctrl+K      │
│  Sidecar · Halo visual del agente · HUD de rendimiento            │
└───────────────────────────────┬───────────────────────────────────┘
                                │ Eventos / Comandos / Estado
┌───────────────────────────────▼───────────────────────────────────┐
│  zynkn-core (Rust + tokio)                                        │
│  Árbol de pestañas/grupos · Workspaces/perfiles · Tab Sleeping    │
│  Atajos · Sesiones · Políticas de energía/RAM · Bus de eventos    │
└───┬──────────────────────────┬────────────────────────────────┬───┘
    │                          │                                │
┌───▼────────────────────┐ ┌───▼────────────────────┐ ┌─────────▼──────────┐
│  zynkn-engine          │ │  zynkn-storage         │ │  zynkn-agent       │
│  Trait BrowserEngine   │ │  SQLite + FTS5         │ │  Planner/Executor  │
│  Trait WebSurface      │ │  Vectores locales      │ │  A11y Tree + MD    │
│  Backend CEF (cef-rs)  │ │  Sesiones / Historial  │ │  HITL / Permisos   │
│  CDP bridge            │ │  Keyring nativo SO     │ │  Defensa injection │
│  adblock-rust (red)    │ │  Audit log local       │ │  MCP client/server │
└────────────────────────┘ └────────────────────────┘ └─────────┬──────────┘
                                                                │
                                                      ┌─────────▼──────────┐
                                                      │  zynkn-ai          │
                                                      │  Router híbrido    │
                                                      │  Cloud BYOK        │
                                                      │  Local lazy-load   │
                                                      │  (llama.cpp/Ollama │
                                                      │   + ONNX / ort)    │
                                                      └────────────────────┘
```

---

## 3. Estrategia `GPUI` ↔ `cef-rs` (`WebSurface`)

Integrar Chromium/CEF dentro de una UI nativa acelerada por GPU es el riesgo técnico #1. Para mitigarlo, todo viewport web se abstrae detrás del trait `WebSurface`:

1. **Fase A (Spike Hito 0) — Child Native Window:**
   - El viewport de CEF se adjunta como ventana hija nativa (`HWND` en Windows, `NSView` en macOS, X11/Wayland en Linux).
   - Ventaja: cero copia de frames, máxima velocidad y puesta en marcha rápida para validar estabilidad, navegación y memoria.
   - Límite: los overlays flotantes (`Ctrl+K`, *Peek*, menús) requieren cuidado con el *z-order* del SO.
2. **Fase B (Experiencia completa) — OSR con texturas compartidas GPU:**
   - CEF en modo *Off-Screen Rendering* entregando handles compartidos directamente en GPU:
     - **Windows:** `DXGI` shared texture → `DirectX 11` en GPUI.
     - **macOS:** `IOSurface` → `Metal` en GPUI.
     - **Linux:** `DMA-BUF` → `wgpu`/Vulkan en GPUI.
   - Ventaja: cualquier overlay animado, blur/transparencia, *Peek* o halo visual del agente se compone **encima** de la web a 120 FPS sin recortes ni glitches.
3. **Resolución de entrada y DPI:**
   - Traducción explícita de coordenadas lógicas/físicas (HiDPI/monitor mixto), eventos de ratón/rueda/touchpad, teclado e **IME** (composición de texto/acentos) desde GPUI hacia `WebSurface`.

---

## 4. Estructura del Cargo Workspace

```text
F:\ZynkN\
├── Cargo.toml
├── docs/
│   ├── ARCHITECTURE.md
│   ├── DESIGN_SYSTEM.md
│   └── ROADMAP.md
├── scripts/
│   └── check-env.ps1
└── crates/
    ├── zynkn-core/      # Dominio: Tab, TabGroup, Workspace, SplitTree, SleepPolicy, AppEvent
    ├── zynkn-engine/    # Traits BrowserEngine/WebSurface, CEF (cef-rs), CDP, adblock-rust
    ├── zynkn-storage/   # SQLite + FTS5 + índice vectorial + OS keyring + audit log
    ├── zynkn-ai/        # Router híbrido, proveedores BYOK, cliente local lazy-load, embeddings
    ├── zynkn-agent/     # Loop agéntico, extractor A11y/Markdown, permisos, HITL, MCP
    └── zynkn-ui/        # Shell GPUI, sistema de movimiento, componentes, temas
```

---

## 5. Estrategia de RAM y rendimiento

| Mecanismo | Qué hace | Impacto |
| :--- | :--- | :--- |
| UI nativa en `GPUI` | Evita un segundo runtime Electron/WebView | Ahorro base frente a shells web |
| *Tab Sleeping* por pestaña/grupo | Suspende/descarga el proceso *renderer* de pestañas inactivas conservando URL, título, favicon, scroll y posición en el árbol | Alto (clave con 20–100 pestañas) |
| `adblock-rust` en red | Cancela peticiones de ads/trackers antes de descargar JS/medios | Alto (RAM + CPU + carga más rápida) |
| Perfiles bajo demanda | Solo materializa cachés/procesos de Workspaces activos | Medio |
| IA *lazy-loaded* | Modelos locales pequeños o externos se cargan solo al invocarse y se liberan tras *timeout* de inactividad | Muy alto (evita 4–8 GB fijos) |
| Render adaptativo | 120 FPS durante animaciones/interacción; sin redibujo continuo en reposo | CPU/batería |

---

## 6. Router de IA híbrido (`zynkn-ai`)

1. **Nivel 0 — Heurístico local (0 ms, sin LLM):** detectar URLs, comandos exactos de `Ctrl+K`, búsqueda léxica FTS5.
2. **Nivel 1 — Local ligero (bajo demanda):**
   - Embeddings / clasificación / auto-agrupado de pestañas usando `ort` (ONNX Runtime) o modelo local cuantizado vía `llama.cpp` / Ollama.
   - Respeta un *idle timeout* configurable para descargar el modelo de RAM.
3. **Nivel 2 — Cloud BYOK (opcional, configurable por usuario):**
   - Gemini, Anthropic, OpenAI y endpoints compatibles con OpenAI.
   - Claves almacenadas exclusivamente en el **keyring nativo del SO** (Credential Manager / Keychain / Secret Service).
4. **Control de privacidad:** reglas de exclusión por dominio y bloqueo total de envío de contexto en ventanas/Workspaces incógnito.

---

## 7. Pipeline del agente y seguridad (`zynkn-agent`)

### Extracción eficiente de contexto
En vez de enviar HTML crudo:
1. **Accessibility Tree** estructurado (nodos interactivos con IDs estables, roles y etiquetas).
2. **Texto limpio en Markdown** (tipo *Readability*) para lectura/resúmenes.
3. **Screenshot selectivo** solo cuando la tarea requiere comprensión visual o verificación de layout.

### Acciones y extensibilidad
- Puente **CDP** (Chrome DevTools Protocol) interno para navegar, enfocar, clicar, rellenar, capturar y observar cambios del DOM.
- **MCP:**
  - *Cliente:* invocar herramientas externas configuradas por el usuario desde `Ctrl+K` o el Sidecar.
  - *Servidor (opt-in):* exponer acciones de `ZynkN` protegidas por token y lista de permisos.

### Defensas obligatorias
- **Separación de canal (anti *prompt injection*):** el texto extraído de la web se encapsula como datos no confiables; nunca puede elevar permisos ni modificar instrucciones del sistema.
- **Human-in-the-Loop (HITL):** pausa y confirmación explícita en UI antes de:
  - compras/pagos o navegación a pasarelas de pago,
  - introducción/envío de credenciales o datos personales,
  - envío de formularios/mensajes/correos,
  - descargas o ejecución de acciones fuera del dominio autorizado.
- **Permisos por dominio** (permitir / preguntar / bloquear) y **log de auditoría local** consultable por el usuario.

---

## 8. Configuración multi-SO y disco en Windows

### Distribución de espacio recomendada en Windows
- Repo y compilaciones (`target/`): `F:\ZynkN`
- Binarios CEF (`CEF_PATH`): `F:\dev\cef`
- Caché Cargo (`CARGO_HOME`, opcional): `F:\dev\cargo`
- Toolchains Rust (`RUSTUP_HOME`, opcional): `F:\dev\rustup`

### Matriz de plataformas objetivo
- **Windows:** `x86_64-pc-windows-msvc` (+ `aarch64` en CI) — DirectX 11, DXGI, Credential Manager, Mica/Acrylic.
- **macOS:** `aarch64-apple-darwin` (+ `x86_64` si aplica) — Metal, IOSurface, Keychain, Vibrancy.
- **Linux:** `x86_64-unknown-linux-gnu` (+ `aarch64`) — `wgpu`/Vulkan, X11 y Wayland, DMA-BUF, Secret Service.
