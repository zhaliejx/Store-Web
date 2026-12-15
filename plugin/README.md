# Twilight Store Paper Connector

Targets Paper 1.21.4+ on Java 21. Configure `api-url` and the shared `api-token` in `plugins/TwilightStore/config.yml`.

## Delivery setup

After the backend receives and verifies a payment, this plugin polls authenticated paid-order claims. Configure `delivery-products` as a mapping from product IDs to console command lists. The plugin substitutes `{player}`, `{order_id}`, `{product_id}`, and `{quantity}` and acknowledges successful dispatch to the API.

Example only (adjust to the permissions plugin and commands installed on your server):

```yaml
delivery-products:
  tw-001:
    - "lp user {player} parent add twilight-premium"
  tw-002:
    - "lp user {player} parent add celestial"
```

Use only commands you trust. Test with a non-production server and PayMongo/PayPal sandbox credentials before enabling real purchases.


## Download

The compiled plugin JAR is published as the `twilight-store-plugin` artifact by the **Build Twilight Store Plugin** GitHub Actions workflow. Open the workflow's latest successful run, download the artifact ZIP, and extract the JAR inside it.

Install the JAR in the Paper server's `plugins/` directory, restart the server, then edit `plugins/TwilightStore/config.yml` with the store API URL, shared API token, and delivery command mappings. Do not share the API token publicly.
