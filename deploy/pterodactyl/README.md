# Twilight Store — Pterodactyl deployment

This egg runs the React storefront and Rust/Axum API in one Pterodactyl server allocation. The Node runtime serves the Vite build, proxies `/api/*` and `/health` to the private Axum listener, and supervises the API process. SQLite is stored at `twilight-store.db in the server working directory`, directly in the persistent Pterodactyl server volume so it does not depend on a separately created subdirectory.

## 1. Publish the runtime image

The GitHub Actions workflow `.github/workflows/pterodactyl-image.yml` builds and publishes:

`ghcr.io/zhaliejx/twilight-store:latest`

The first successful workflow run must finish before the egg can start. If the GitHub Container Registry package is private, make it public in the package settings or configure node image-pull credentials.

## 2. Import the egg

In the Pterodactyl admin panel:

1. Open **Nests**, choose or create a nest named **Twilight Store**.
2. Select **Import Egg** and upload `deploy/pterodactyl/egg-twilight-store.json`.
3. Confirm the Docker image is `ghcr.io/zhaliejx/twilight-store:latest`.
4. Create a server using this egg and allocate one TCP port.
5. Keep the server's normal persistent `/home/container` volume.

## 3. Configure variables

Required before first public startup:

- `SERVER_PORT`: set this to the server's allocated primary port.
- `PUBLIC_STORE_URL`: the complete public HTTPS storefront origin, e.g. `https://store.example.com` (no trailing slash).
- `INITIAL_USER`, `INITIAL_GMAIL`, and a strong `INITIAL_PASS` (at least 16 characters).
- `PLUGIN_API_TOKEN`: a long random secret shared with the Paper plugin.

Optional payment configuration:

- `PAYMONGO_SECRET_KEY` and `PAYMONGO_WEBHOOK_SECRET`
- `PAYPAL_CLIENT_ID`, `PAYPAL_CLIENT_SECRET`, and `PAYPAL_WEBHOOK_ID`
- `PAYPAL_BASE_URL`: use `https://api-m.sandbox.paypal.com` while testing; use the live API only after approval and testing.

The egg sets the API's CORS origin from `PUBLIC_STORE_URL`. Keep the storefront and API on the same public origin; the Node frontend server reverse-proxies API paths internally.

## 4. DNS and HTTPS

Point your domain to the node's public IP and proxy/forward the allocated TCP port through a reverse proxy such as Caddy or Nginx. Terminate TLS at that reverse proxy. PayMongo and PayPal webhooks require a publicly reachable HTTPS endpoint:

- `https://store.example.com/api/webhooks/paymongo`
- `https://store.example.com/api/webhooks/paypal`

Register the webhook URLs in the respective provider dashboards and subscribe to the event types documented in `server/README.md`.

## 5. Paper plugin

Set the plugin's `api-url` to the public store origin and `api-token` to the exact same `PLUGIN_API_TOKEN`. Configure each product's delivery commands in the plugin before selling it.

## Notes

- The SQLite database is persistent at `twilight-store.db in the server working directory`; back it up regularly.
- Do not put payment credentials in the frontend or Git repository.
- Change all example/default admin credentials before exposing the store.
- Run sandbox transactions and confirm webhook delivery and in-game fulfilment before accepting real payments.
- The Pterodactyl egg does not configure DNS, TLS, firewall rules, or node-level Docker image allowlists; those remain host-level tasks.
