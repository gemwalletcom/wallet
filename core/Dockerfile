FROM mirror.gcr.io/library/rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS chef
RUN rustup default 1.101.0 && cargo install --locked cargo-chef --version 0.1.77
WORKDIR /app
ENV CARGO_INCREMENTAL=0 \
    CARGO_TERM_COLOR=always

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder-core
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json \
    --package api --package daemon
# Runtime config is read at startup, not compiled in: keep it out of the build
# layer so a config-only change doesn't recompile the workspace.
COPY --exclude=Settings.yaml --exclude=apps/dynode/config.yml . .
RUN cargo build --release --package api --package daemon && cp target/release/api target/release/daemon /app/

FROM chef AS builder-dynode
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json \
    --package dynode
COPY --exclude=Settings.yaml --exclude=apps/dynode/config.yml . .
RUN cargo build --release --package dynode && cp target/release/dynode /app/

# Shared runtime base
FROM mirror.gcr.io/library/debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS runtime-base
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends openssl ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app

# Core runtime image
FROM runtime-base AS core
RUN apt-get update && apt-get install -y --no-install-recommends libpq5 && rm -rf /var/lib/apt/lists/*
COPY --from=builder-core /app/api /app/daemon /app/
COPY Settings.yaml /app/
USER nobody
CMD ["sh", "-c", "/app/${BINARY}"]

# Dynode runtime image
FROM runtime-base AS dynode
COPY --from=builder-dynode /app/dynode /app/
COPY apps/dynode/config.yml /app/
USER nobody
CMD ["/app/dynode"]
