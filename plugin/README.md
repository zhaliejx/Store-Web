# Twilight Store Paper Connector

Targets Paper 1.21.4+ on Java 21. Configure `api-url` and the shared `api-token` in `plugins/TwilightStore/config.yml`.

The connector currently establishes authenticated API polling. Paid-order claiming, idempotent delivery, and command execution are intentionally not enabled yet; those require the verified payment webhook and claim/acknowledgement protocol to be completed first. Do not add real delivery commands until that protocol is implemented and tested.
