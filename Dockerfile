# Multi-stage build for scout-server
# Stage 1: Build
FROM rust:1.83-slim-bookworm AS builder

WORKDIR /src

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy workspace
COPY Cargo.toml Cargo.lock ./
COPY crates/scout-core crates/scout-core/
COPY crates/scout-server crates/scout-server/

# Build release binary
RUN cargo build --release -p scout-server

# Stage 2: Runtime
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /src/target/release/scout-server /usr/local/bin/scout-server

EXPOSE 8080

ENV PORT=8080
ENV BIND=0.0.0.0

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD wget -qO- http://localhost:${PORT}/health || exit 1

ENTRYPOINT ["scout-server"]
CMD ["--port", "8080"]
