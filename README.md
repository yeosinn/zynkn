# ZynkN

Navegador web nativo, rápido, con bajo consumo de RAM, animaciones fluidas a 120 FPS e IA agéntica híbrida (local + cloud).

## Stack principal

- **Motor web (C++):** Chromium vía **CEF** (`cef-rs` / Chrome DevTools Protocol)
- **UI y animaciones (Rust):** **`GPUI`** (DX11 en Windows, Metal en macOS, `wgpu`/Wayland-X11 en Linux)
- **Core y concurrencia:** **Rust** + `tokio`
- **Bloqueo y privacidad:** **`adblock-rust`** + `keyring` nativo del SO
- **Almacenamiento y memoria semántica:** `SQLite` + `FTS5` + índice vectorial local
- **IA híbrida:** Router bajo demanda (local con `llama.cpp` / Ollama / `ort` ONNX + cloud BYOK: Gemini, Anthropic, OpenAI)
- **Extensibilidad:** MCP (cliente + servidor) con capa de seguridad anti *prompt-injection* y confirmación humana (HITL)

## Documentación

- [Arquitectura técnica](docs/ARCHITECTURE.md)
- [Sistema de diseño y animaciones](docs/DESIGN_SYSTEM.md)
- [Hoja de ruta por hitos](docs/ROADMAP.md)

## Comprobación del entorno (Windows)

Para verificar espacio en disco, sistema de archivos (`NTFS`), variables de entorno y toolchain (`rustc`, `cargo`, `MSVC`, `cmake`, `git`, `ninja`, `ollama`), ejecuta:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\check-env.ps1
```

## Recomendación para no llenar `C:`

Mantén el código, los binarios de CEF y (opcionalmente) los cachés de Rust en `F:`:

- `CEF_PATH` → `F:\dev\cef`
- `CARGO_HOME` → `F:\dev\cargo` *(opcional)*
- `RUSTUP_HOME` → `F:\dev\rustup` *(opcional)*
