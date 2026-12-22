# Contributing

## Set up

```sh
git clone https://github.com/MannanSaood/Sennet.git
cd Sennet
```

| Part | You need |
|---|---|
| `agent/` | Stable Rust. Linux or WSL 2 to record |
| `backend/` | Go 1.24 or newer |
| `web/` | Node.js 22 or newer |
| Kernel probes | clang 18, llvm 18 and libbpf headers, only when changing them |

The compiled probes are checked in, so `cargo build` needs no eBPF tools.

## Test

Run the checks for the part you changed. CI runs them all.

```sh
cd agent && cargo test --locked && cargo clippy --locked --all-targets
cd backend && go test ./... && go vet ./...
cd web && npm ci && npm run lint && npm run build && npm run test:browser
cd sdk/python && python -m unittest -v
```

### The failure lab

Any change to recording or verdicts must pass the lab. It breaks real connections and checks each
verdict. It needs Linux, root, `nftables`, `iproute2` and Python 3.12 or newer:

```sh
cd agent && cargo build && cd ..
sudo python3 tests/failure_lab.py agent/target/debug/sennet
```

A new cause needs a new lab case. A verdict may be uncertain, but never wrong.

### Kernel probes

After editing `agent/connection-probes`, rebuild the objects and commit them. CI fails if they differ:

```sh
sudo apt install clang-18 llvm-18 libbpf-dev
sh agent/connection-probes/build.sh
```

See [`agent/EBPF_BUILD.md`](https://github.com/MannanSaood/Sennet/blob/main/agent/EBPF_BUILD.md) for details.

### These docs

```sh
pip install mkdocs-material mkdocs-minify-plugin
mkdocs serve
```

`docs/connection-failures.md` also appears in the web app. Keep
`web/src/content/docs/connection-failures.md` identical.

## Send a pull request

1. Work on a branch.
2. Add a test that fails without your change.
3. Say what you ran, and what you could not test.

Never commit credentials, recordings from real servers or local databases.

## License

Contributions are licensed under the Apache License 2.0. The kernel probes in `agent/connection-probes`
are GPL-2.0-only or BSD-2-Clause.
