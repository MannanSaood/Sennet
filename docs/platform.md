# The Sennet platform

A self-hosted server and web workspace for traces, logs, metrics, agent runs, network counters and
financial events. It is separate from the `sennet watch`, `record` and `why` commands: those need no
server, and connection failures do not appear in the workspace yet.

!!! warning "Evaluation only"
    The Compose stack runs one replica of everything. High availability, sustained load, restore and
    regulatory compliance are not established. See the
    [current status](https://github.com/MannanSaood/Sennet/blob/main/docs/implementation-status.md).

## What you can investigate

| Surface | Available now | Boundary |
|---|---|---|
| Applications | Traces, logs, metrics, dependencies, waterfalls | No long-term rollups |
| Agent runs | Handoffs, retries, loops, token and cost provenance, critical path | No evaluation pipelines |
| Financial events | Exact decimals, sequence gaps, invalid transitions | Operational evidence, not a ledger |
| Network | Linux interface packet and byte counters | No per-connection data |
| Workspace | Saved views, dashboards, monitors | Members and keys are managed through the API only; no notification provider |

Demo data is always labelled and never appears in a workspace.

## Run it locally

You need Go 1.24 or newer and Node.js 22 or newer. Start the server in PowerShell. The login token must
be at least 24 characters and must not start with `sk_`, `ses_`, `col_` or `enr_`:

```powershell
$env:SENNET_AUTH_MODE = 'development'
$env:SENNET_DEVELOPMENT_SESSION_TOKEN = 'replace-with-a-local-random-token'
$env:INIT_API_KEY = 'sk_' + [guid]::NewGuid().ToString('N')
echo $env:INIT_API_KEY
cd backend
go run .
```

Start the workspace in a second terminal, with the same login token:

```powershell
$env:VITE_SENNET_DEVELOPMENT_SESSION_TOKEN = 'replace-with-a-local-random-token'
$env:VITE_SENNET_DEVELOPMENT_TENANT = 'local'
cd web
npm ci
npm run dev
```

Open <http://localhost:5173>. To send labelled evaluation data, use the key printed by the first terminal:

```powershell
$env:SENNET_API_KEY = 'sk_the_printed_key'
python examples/send_fixture.py
```

## Run the streaming stack

Set random values for `SENNET_POSTGRES_PASSWORD`, `SENNET_CLICKHOUSE_PASSWORD`, `SENNET_OPERATOR_TOKEN`
and `SENNET_DEVELOPMENT_SESSION_TOKEN`, plus `INIT_API_KEY` if programs will send data. Then:

```sh
docker compose -f deploy/compose.yaml up --build --wait
```

Open <http://localhost:8088>. CI starts this stack, sends data and queries it back on every change.

## Send data

- **OpenTelemetry**: OTLP/HTTP to `/v1/traces`, `/v1/logs` and `/v1/metrics`, as JSON or protobuf.
  [`deploy/otel-collector.yaml`](https://github.com/MannanSaood/Sennet/blob/main/deploy/otel-collector.yaml) has a persistent queue.
- **Events**: `POST /api/events`, 1 to 1,000 records with stable IDs.
- **Python**: [`sdk/python/sennet.py`](https://github.com/MannanSaood/Sennet/blob/main/sdk/python/sennet.py), with a disk outbox.
- **Interface counters**: `sennet start` on Linux. See [configuration](config_reference.md#platform-agent).

Programs authenticate with an integration key; people sign in. See
[identity](config_reference.md#identity).

## Deploy it

Read [deployment](DEPLOY.md) first. `SENNET_ENV=production` refuses to start without PostgreSQL, Kafka
and ClickHouse.
