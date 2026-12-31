# Multi-stage Rust build -> minimal Debian runtime (~25-35 MB)
FROM rust:1-bookworm AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY migrations ./migrations
COPY src ./src
RUN cargo build --release --locked 2>/dev/null || cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -s /usr/sbin/nologin zynkn \
    && mkdir -p /updates \
    && chown zynkn:zynkn /updates
COPY --from=builder /app/target/release/zynkn-server /usr/local/bin/zynkn-server
USER zynkn
ENV SYNC_PORT=18420
ENV UPDATES_DIR=/updates
EXPOSE 18420
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s CMD curl -fsS http://127.0.0.1:${SYNC_PORT:-18420}/health || exit 1
ENTRYPOINT ["/usr/local/bin/zynkn-server"]
