# Sistema de diseño y animaciones — ZynkN

## 1. Filosofía visual

- **Rápido antes que llamativo:** una animación en un navegador diario solo es buena si *aclara* dónde ocurrió el cambio y nunca hace esperar al usuario.
- **0% CPU en reposo:** sin bucles de animación continuos cuando nada cambia.
- **Accesible:** opción **Reducir movimiento** que desactiva desplazamientos/muelles y deja transiciones instantáneas o *fade* mínimo.
- **Jerarquía limpia:** el contenido web manda; el *chrome* del navegador se siente ligero, nítido y desaparece fácilmente (*Modo Zen*).

---

## 2. Reglas de movimiento (120 FPS)

| Tipo de transición | Duración objetivo | Curva / física | Notas |
| :--- | :--- | :--- | :--- |
| Micro-feedback (hover, foco, iconos) | `80–120 ms` | Ease-out rápido | Nunca bloquear el click |
| Abrir/cerrar pestaña o reordenar | `140–180 ms` | *Spring* amortiguado (sin rebote exagerado) | El espacio fluye suavemente al arrastrar |
| Colapsar/expandir grupo de pestañas | `160–220 ms` | *Spring* amortiguado | Muestra contador y punto de estado dormido |
| Command Palette (`Ctrl+K`) / *Peek* | `140–190 ms` | Escala `0.97 → 1.0` + opacidad | Se siente instantánea al escribir |
| Sidecar retráctil / *Modo Zen* | `180–240 ms` | *Spring* firme | Preserva FPS durante el *resize* |
| Cambio de Workspace | `150–200 ms` | *Slide* sutil + acento de color | Nunca marea ni tapa la pantalla |
| Halo del agente sobre página | Continuo solo mientras actúa | Pulso muy sutil (baja opacidad) | Indica exactamente qué elemento inspecciona/clica |

---

## 3. Componentes clave de UX

### Grupos de pestañas inteligentes
- Arrastrar una pestaña sobre otra (con *delay* breve de confirmación) o desde el menú crea un grupo.
- Propiedades: nombre, color de acento, icono opcional, estado (`expandido` / `colapsado`), política de *auto-sleep* y resumen vivo opcional.
- Indicador visual sutil para pestañas dormidas (menor contraste / icono de descanso), sin recargar visualmente la barra.
- Acción **Ordenar con IA**: propone una agrupación en vista previa antes de aplicarla (siempre reversible con deshacer).

### Workspaces (Espacios)
- Ejemplos iniciales: *Personal*, *Trabajo*, *Dev*, *Investigación*.
- Cada Espacio tiene:
  - paleta de acento propia (tema oscuro/claro adaptable),
  - perfil/sesión de cookies configurable (aislado o compartido),
  - pestañas fijadas (*Pinned Tabs*) persistentes,
  - grupos y estado de *Split View* independientes.

### Split View dinámico
- Arrastrar una pestaña al borde izquierdo/derecho/inferior divide el viewport (hasta 4 paneles).
- Divisor interactivo suave, botón rápido para intercambiar paneles o acoplar una pestaña como Sidecar paralelo.

### Peek (Vista previa flotante)
- `Shift+Click` (o atajo configurable) abre un enlace en un mini-viewport centrado encima de la página actual.
- Dos acciones de un clic: **Expandir a pestaña** o **Cerrar** (`Esc`).

### Command Palette unificada (`Ctrl+K`)
Una sola entrada rápida con categorías filtrables:
- Navegación (URL / búsqueda)
- Pestañas y grupos abiertos (incl. dormidas)
- Historial léxico (FTS5) y semántico (vectorial)
- Comandos del navegador (*dormir inactivas*, *dividir vista*, *crear grupo*, *modo zen*)
- Pregunta rápida a la IA / lanzar acción agéntica con prefijos claros (p. ej. `?` o `@`)

### Sidecar contextual
- Consciente por defecto de la pestaña activa, con chips explícitos para añadir contexto: `@tab`, `@grupo:Nombre`, `@espacio`, `@historial`.
- Respuestas con **citas clicables** que saltan o resaltan la pestaña/sección fuente.
- Tarjeta viva por grupo: síntesis compacta y opción de exportar a nota/tabla Markdown local.

### Transparencia del agente y HUD de rendimiento
- **Confirmación HITL:** tarjeta clara junto al viewport mostrando acción exacta, dominio y datos afectados (Permitir una vez / Permitir en dominio / Cancelar).
- **HUD discreto de rendimiento:** RAM total estimada, MB liberados por *Tab Sleeping* y bloqueos de `adblock-rust`.

---

## 4. Superficies y temas

- **Windows 11:** soporte opcional de Mica/Acrylic en el marco exterior (`GPUI`).
- **macOS:** Vibrancy nativa.
- **Linux:** fondo sólido/translúcido según compositor (Wayland/X11).
- Tokens de tema centralizados en `zynkn-ui` (colores de superficie, texto, bordes, acento del Workspace, estados semánticos, radios y espaciados) para soportar modo oscuro/claro y temas de acento sin tocar componentes.
