FROM rust:1-bookworm AS builder
WORKDIR /app
COPY server/Cargo.toml server/Cargo.toml
COPY server/src server/src
COPY server/migrations server/migrations
WORKDIR /app/server
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/server/target/release/twilight-store-api /usr/local/bin/twilight-store-api
ENV RUST_LOG=info
EXPOSE 10000
CMD ["/usr/local/bin/twilight-store-api"]
