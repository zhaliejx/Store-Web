# Generic Node.js container deployment

This deployment runs the storefront and API in one Node.js process. It does not require the custom Docker image, Rust runtime, Cargo, or a second API allocation.

## Requirements

- Node.js 22.13.0 or newer (Node 24 LTS recommended). The backend uses the built-in node:sqlite module.
- One public Pterodactyl allocation.
- Persistent server working directory.

## Install and start

Upload or clone the repository into the container working directory. Copy .env.example to .env and configure the variables. Use this Pterodactyl startup command:

~~~sh
npm install --no-audit --no-fund && npm start
~~~

The root postinstall script installs the frontend dependencies. The start script builds the frontend and starts server.mjs. The process binds to 0.0.0.0 and uses Pterodactyl's SERVER_PORT allocation when present, otherwise PORT, then 8080.

## Environment

Configure PORT to the assigned primary allocation, DATABASE_URL=sqlite://twilight-store.db, PUBLIC_STORE_URL, INITIAL_USER, INITIAL_PASS, INITIAL_GMAIL, and PLUGIN_API_TOKEN. Add PayMongo and PayPal credentials when those providers are ready.

## Minecraft plugin

Set api-url to https://store.twilightsmp.com and api-token to the exact same value as PLUGIN_API_TOKEN. The plugin uses the storefront same-origin API routes and does not need a separate API allocation.

## Webhooks

- PayMongo: https://store.twilightsmp.com/api/webhooks/paymongo
- PayPal: https://store.twilightsmp.com/api/webhooks/paypal

The public hostname must provide HTTPS and route to this Node.js process. Cloudflare DNS alone does not forward arbitrary ports.

## Important

Keep .env private. Keep the working directory and SQLite database persistent and back up the database. Do not send the plugin token over plain HTTP. The original Rust API and custom Docker deployment remain available; this Node-native runtime is the generic-container alternative.
