# Installation

> Looking for connection failures? Install the `sennet` command; it needs no server, account or key. See [Connection failures](/docs/connection-failures).

The steps below run the optional platform.

Configure Firebase login verification (or the documented non-production development session) and start the Go backend and web development server:

```sh
cd backend
go run .
```

```sh
cd web
npm ci
npm run dev
```

Open http://localhost:5173 and sign in. The browser supplies its short-lived login token automatically.

Send OTLP/HTTP to port 8080 using `/v1/traces`, `/v1/logs`, or `/v1/metrics` with `Authorization: Bearer <integration-key>`. JSON and protobuf payloads and gzip encoding are supported. Configure a persistent queue in your OpenTelemetry Collector.

For explicit local evaluation data, start the backend with `INIT_API_KEY` set to a random `sk_` value, set `SENNET_API_KEY` to the same value, and run `python examples/send_fixture.py` from the repository root. People sign in; programs use an integration key.

Use the streaming compose deployment for PostgreSQL metadata, Kafka ingestion and ClickHouse analytics. Its single replicas are for evaluation; production replication, TLS, backups and capacity tests must be configured separately.
