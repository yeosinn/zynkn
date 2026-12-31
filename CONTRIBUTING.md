# Contribuir a ZynkN

¡Gracias por tu interés en contribuir a ZynkN!

## Formas rápidas de ayudar

1. **Extensiones comunitarias (Manifest v1):** prueba nuevas hojas CSS o scripts ligeros para sitios populares.
2. **Reportes de bugs:** incluye versión, pasos para reproducir y cualquier log de `stderr` (sin datos sensibles ni contraseñas).
3. **Pull Requests:** mantén los cambios pequeños, ejecuta los tests correspondientes y respeta las reglas de cero advertencias de `cargo`.

## Comprobaciones antes de abrir PR

```powershell
cargo test -p zynkn-core
cargo test -p zynkn-engine --no-default-features
cargo test --manifest-path server/Cargo.toml
```

## Convenciones

- **Nunca** subas `target/`, `.zynkn-profile/`, `dist/`, `.env` ni claves/contraseñas.
- Mantén las dependencias al mínimo (preferimos WinHTTP / APIs nativas cuando basta).
