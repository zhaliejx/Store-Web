# Build the Rust API.
FROM rust:1-bookworm AS api-builder
WORKDIR /src/server
COPY server/Cargo.toml ./Cargo.toml
COPY server/src ./src
COPY server/migrations ./migrations
RUN cargo build --release

# Build the React storefront.
FROM node:22-bookworm-slim AS web-builder
WORKDIR /src/web
COPY web/package.json ./package.json
COPY web/ ./
RUN npm install --no-audit --no-fund
RUN npm run build

# Runtime image used by the Pterodactyl egg.
FROM node:22-bookworm-slim
ENV NODE_ENV=production \
    API_PORT=8081 \
    SERVER_PORT=8080 \
    DATABASE_URL=sqlite:///home/container/data/twilight-store.db \
    RUST_LOG=info
WORKDIR /opt/twilight-store
RUN mkdir -p /home/container/data && chown -R node:node /home/container
COPY --from=api-builder /src/server/target/release/twilight-store-api /usr/local/bin/twilight-store-api
COPY --from=web-builder /src/web/dist ./web/dist
COPY deploy/pterodactyl/server.mjs ./server.mjs
EXPOSE 8080
CMD ["node", "/opt/twilight-store/server.mjs"]
