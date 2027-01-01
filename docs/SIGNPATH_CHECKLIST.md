# Checklist: Firma gratuita Open Source con SignPath.io

ZynkN es open source (`MIT OR Apache-2.0`). Para eliminar el aviso **Windows SmartScreen** en `ZynkN-Setup-v*-win64.exe` y ganar máxima confianza sin pagar un certificado EV comercial (~300 €/año), puedes solicitar **firma gratuita** en [SignPath.io](https://signpath.io/) (OSS program).

## Requisitos
1. Repositorio público (`https://github.com/yeosinn/zynkn`) con licencia OSI (`MIT` / `Apache-2.0`).
2. Builds reproducibles desde **GitHub Actions** (ya tienes `.github/workflows/ci.yml`; añadir un job `release-windows` que compile `zynkn.exe` y `ZynkN-Setup-*.exe` en runners oficiales).
3. Política de privacidad y seguridad clara (ya incluidas en `SECURITY.md` y `README.md`).

## Pasos
1. Crear cuenta en **SignPath Foundation** (`https://signpath.org/`) y enlazar el repositorio `yeosinn/zynkn`.
2. Configurar en SignPath:
   - **Organization / Project**: `ZynkN`
   - **Signing Policy**: `release-signing` (aprobación manual por ti antes de firmar cada tag).
   - **Artifact Configuration**: `zynkn.exe` y `ZynkN-Setup-*.exe`.
3. Añadir el step oficial `signpath/github-action-submit-signing-request@v1` en el workflow de release (usando `SIGNPATH_API_TOKEN` en GitHub Secrets).
4. Subir los binarios **firmados** a GitHub Releases y actualizar `SHA256SUMS.txt` y `latest.json`.

## Mientras tanto (Beta con amigos)
- Mantener **Inno Setup** (`installer/zynkn.iss`) como instalador oficial: tiene menor tasa de falsos positivos que un auto-extractor propio sin firma.
- Avisar a tus amigos de que, hasta activar SignPath, verán *"Windows protegió su PC"* → pulsar **Más información → Ejecutar de todas formas** (y comprobar SHA-256 en la release si quieren verificar integridad).
