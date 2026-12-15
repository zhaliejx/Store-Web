# Twilight Store Web

React + TypeScript storefront built with Vite.

## Run

```sh
cp .env.example .env
npm install
npm run dev
```

Set `VITE_API_URL` to the Rust API origin. The catalog loads from `GET /api/products`. Checkout requires the API and provider credentials.

The dashboard accepts the `ADMIN_API_TOKEN` configured on the server. The token is kept in component state and sent as a bearer header; it is not written to local storage.

The logo is bundled in `public/twilight-logo.png`. The design uses the uploaded screenshots as a visual reference for the deep navy, pale ice-blue and editorial typography direction.
