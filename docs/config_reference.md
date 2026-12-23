# Configuration reference

`sennet watch`, `record` and `why` need no configuration, account or API key. Run each with `--help` for
its options. Everything below is for the [optional platform](platform.md).

## Identity

| Who | Credential | Where it comes from |
|---|---|---|
| People | Firebase login token | Signing in to the workspace |
| Programs that send data | `sk_` integration key | `INIT_API_KEY` at startup, or `POST /api/keys` |
| Enrolled collectors | `enr_` once, then `col_` for 15 minutes | `/api/collector-enrollments` |

The server stores only hashes of the keys it issues, and shows each one once. The workspace has no screen
for keys. An owner or administrator lists them with `GET /api/keys` and revokes one with
`DELETE /api/keys?id=...`.

Changing `INIT_API_KEY` adds the new key but **does not revoke the old one**. Revoke it as well. The
startup key is an administrator and does not expire, so give each program its own `ingest` key.

A signed-in person must name a workspace in the `X-Sennet-Workspace` header, and must already be a member
of it with a role: `owner`, `admin`, `editor`, `viewer` (or `reader`) or `ingest`. Firebase custom claims
do not grant access.

!!! warning "First member"
    An owner or administrator adds people with `POST /api/memberships`, then `POST /api/role-assignments`.
    There is no supported command yet to create the *first* member of a new Firebase installation.

## Server

| Variable | Default | Purpose |
|---|---|---|
| `SENNET_AUTH_MODE` | `firebase` | `development` is for local use and is refused in production |
| `FIREBASE_SERVICE_ACCOUNT_JSON` or `_PATH` | none | Verifies Firebase logins. Without either, nobody can sign in |
| `SENNET_DEVELOPMENT_SESSION_TOKEN` | none | Local login, 24 characters or more, not starting with `sk_`, `ses_`, `col_` or `enr_` |
| `SENNET_DEVELOPMENT_TENANT` | `local` | Workspace for the local login |
| `INIT_API_KEY` | none | First integration key: `sk_`, 24 characters or more |
| `SENNET_BOOTSTRAP_TENANT` | `local` | Workspace for `INIT_API_KEY` |
| `SENNET_BIND`, `PORT` | `127.0.0.1`, `8080` | Listening address |
| `SENNET_ALLOWED_ORIGINS` | local web app | Exact browser origins, comma-separated |
| `SENNET_TRUSTED_PROXIES` | none | Load balancer IPs or CIDRs whose `X-Forwarded-For` is believed |
| `SENNET_OPERATOR_TOKEN` | none | Unlocks `/internal/metrics`; never give it to a browser |

[Deployment](DEPLOY.md) covers roles, PostgreSQL, Kafka, ClickHouse and archives.

## Platform agent

`sennet start` sends interface counters to a platform server. It reads `/etc/sennet/config.yaml`:

```yaml
api_key: "sk_REPLACE_WITH_INGEST_KEY"
server_url: "https://your-sennet-server.example"
interface: "eth0"
heartbeat_interval_secs: 30
state_dir: "/var/lib/sennet"
log_level: "info"
```

`SENNET_API_KEY`, `SENNET_SERVER_URL`, `SENNET_INTERFACE`, `SENNET_HEARTBEAT_INTERVAL` and
`SENNET_LOG_LEVEL` can be used instead. The agent uses an integration key; it does not use collector
enrollment yet.
