FROM node:22-alpine
WORKDIR /app
COPY server.mjs ./
RUN mkdir -p /data /updates && chown -R node:node /app /data /updates
USER node
ENV SYNC_PORT=18420
ENV DATA_DIR=/data
ENV UPDATES_DIR=/updates
EXPOSE 18420
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO- http://127.0.0.1:${SYNC_PORT:-18420}/health || exit 1
CMD ["node", "server.mjs"]
