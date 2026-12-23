# How it works

## Connection failures

```text
 Linux kernel                     sennet record / watch          sennet why
┌──────────────────────────┐     ┌──────────────────────┐     ┌────────────────────────┐
│ probes on TCP state,     │     │ adds host, process   │     │ finds failures, matches│
│ resets, retransmits,     │ ──▶ │ and time; writes one │ ──▶ │ the other server's     │
│ refusals and drops       │     │ JSON line per event  │     │ recording, gives a     │
│ + short history per      │     │ to a rotating file   │     │ verdict and next step  │
│   connection             │     └──────────────────────┘     └────────────────────────┘
└──────────────────────────┘
```

1. **Probes** in [`agent/connection-probes`](https://github.com/MannanSaood/Sennet/blob/main/agent/connection-probes/connections.bpf.c) keep a short
   history of each connection in the kernel, so the evidence exists before anything breaks. They use
   CO-RE, so one build adapts to each kernel's own layout.
2. **The recorder** ([`record.rs`](https://github.com/MannanSaood/Sennet/blob/main/agent/src/record.rs)) writes how connections end to a file only
   root can read. A full file (100 MB by default) becomes `.1` and a new one starts.
3. **The analysis** ([`why.rs`](https://github.com/MannanSaood/Sennet/blob/main/agent/src/why.rs)) runs on the file alone, on any machine. With
   `--peer`, it matches both ends by TCP sequence numbers, which normally survive NAT.

Every verdict is `PROVEN`, `LIKELY` or `UNPROVEN`. Packet contents are never recorded, and nothing is
sent over the network.

## The optional platform

```text
OTLP, events, sennet start ──▶ gateway ──▶ Kafka ──▶ storage consumer ──▶ ClickHouse
                                  │                                            │
                              PostgreSQL ◀──────── query-control ◀─────────────┘
                       (identity and settings)           ▲
                                                   web workspace
```

- The **gateway** authenticates each request, sets the workspace itself and confirms receipt only after
  Kafka does.
- The **storage consumer** commits its position only after ClickHouse has the data. Retried events keep
  their IDs, so duplicates collapse.
- **Query-control** serves the workspace, always limited to one workspace and a time range.
- For local use, one process runs every role with SQLite and no Kafka or ClickHouse.

See [the platform](platform.md), [configuration](config_reference.md) and [deployment](DEPLOY.md).
