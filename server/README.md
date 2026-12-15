# Twilight Store API

The Rust/Axum service owns product prices, order creation, payment provider credentials, payment verification, and plugin delivery claims.

## Run locally

```sh
cp .env.example .env
# Fill in ADMIN_API_TOKEN, PLUGIN_API_TOKEN and payment credentials.
cargo run
```

SQLite is created automatically and the initial demo catalog is seeded on first startup.

## Configuration

- `ADMIN_API_TOKEN`: bearer token used by the dashboard to create/remove products.
- `PLUGIN_API_TOKEN`: shared bearer token used by the Paper connector.
- `PAYMONGO_SECRET_KEY`: PayMongo test/live secret key. Hosted Checkout v2 creates GCash (`gcash`) and Maya (`paymaya`) sessions.
- `PAYMONGO_WEBHOOK_SECRET`: signing secret for the PayMongo webhook endpoint. Register `https://YOUR_API_HOST/api/webhooks/paymongo` and subscribe to `checkout_session.payment.paid`.
- `PAYPAL_CLIENT_ID` and `PAYPAL_CLIENT_SECRET`: PayPal REST app credentials. Use the sandbox base URL while testing.
- `PAYPAL_WEBHOOK_ID`: the webhook ID shown in the PayPal REST app after registering the API webhook. Subscribe to `PAYMENT.CAPTURE.COMPLETED` and point it to `https://YOUR_API_HOST/api/webhooks/paypal`.
- `PUBLIC_STORE_URL`: browser-facing storefront URL used for provider return URLs.
- `WEB_ORIGIN`: exact browser origin allowed by CORS.

Never commit real secrets. Use test credentials first and verify webhook delivery before enabling production sales.

## Important behavior

- Prices are loaded from SQLite; the browser cannot set the order total.
- PayMongo payments are marked paid only after a valid signed webhook, matching checkout session and matching amount.
- PayPal is captured server-side after the buyer returns from PayPal; the capture response and amount are checked before marking an order paid.
- The plugin can only claim paid orders. Configure each product's delivery commands in the Paper plugin before selling it.
- The admin dashboard currently supports adding and removing products. Admin authentication is a shared bearer token and should be replaced with owner accounts/roles before a public multi-admin deployment.
