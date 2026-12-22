# Building the eBPF programs

You only need this when changing kernel code. The compiled objects are checked in, so
`cargo build` works without any eBPF tools.

## Connection probes (`sennet record`, `sennet watch`)

Source: [connection-probes/connections.bpf.c](connection-probes/connections.bpf.c)

```bash
sudo apt install clang-18 llvm-18 libbpf-dev   # Ubuntu 24.04
sh connection-probes/build.sh
```

CI rebuilds both objects with the same Ubuntu 24.04 packages and fails if they differ.

Then prove the change against real failures. This needs root, `nftables`, `iproute2` and
Python 3.12 or newer, and works in WSL 2:

```bash
cargo build
sudo python3 ../tests/failure_lab.py target/debug/sennet
```

## Interface counters (`sennet top`)

Source: [sennet-ebpf/src/main.rs](sennet-ebpf/src/main.rs)

```bash
rustup toolchain install nightly --component rust-src
cargo install bpf-linker
cd sennet-ebpf
cargo +nightly build --target bpfel-unknown-none -Z build-std=core --release
cp target/bpfel-unknown-none/release/sennet-ebpf ../ebpf/sennet_ebpf.bin
```
