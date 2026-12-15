# Twilight Store

A configurable digital-goods storefront with a Rust API and a Paper companion plugin.

## Project layout

- `web/` — React + TypeScript storefront and admin interface.
- `server/` — Rust Axum API, SQLite persistence, and payment-provider adapters.
- `plugin/` — Paper companion plugin for Minecraft server-side delivery.
- `References/` — original design references supplied by the project owner.

## Payment architecture

- **GCash and Maya (PayMaya):** PayMongo hosted checkout. Configure separate payment-method availability in the dashboard; provider account approval and API credentials are required.
- **PayPal:** PayPal Orders API with server-side order creation and capture.
- Never put provider secrets in the browser or commit them to Git.

## Development

Web app:
```sh
cd web
npm install
npm run dev
```

Rust API:
```sh
cd server
cargo run
```

Paper plugin:
```sh
cd plugin
./gradlew build
```

See each component README for configuration. Payment processing remains disabled until valid provider credentials and webhook verification secrets are configured.
