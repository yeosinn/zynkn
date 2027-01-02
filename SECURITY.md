# Política de Seguridad

## Reportar una vulnerabilidad

Si encuentras un fallo de seguridad en el navegador, el sistema de extensiones o el servicio de sincronización, **no abras un issue público** con detalles explotables.

Abre un aviso privado en GitHub (**Security → Advisories → Report a vulnerability**) incluyendo:
- Descripción del problema y su impacto estimado.
- Pasos mínimos para reproducirlo.
- Versión de ZynkN y sistema operativo.

## Buenas prácticas para despliegues propios

- Usa **claves SSH (`ed25519`)** para desplegar en tu VPS; nunca guardes contraseñas en scripts ni en issues.
- Mantén `SYNC_PORT` enlazado a `127.0.0.1` detrás de **Cloudflare Tunnel** o **Caddy/Nginx** con HTTPS.
- Rota `POSTGRES_PASSWORD` y los tokens si sospechas cualquier exposición.
