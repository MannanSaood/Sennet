#!/bin/sh
# Rebuild the checked-in probe objects. CI fails if they differ from the source.
# Needs clang 18, llvm-strip and libbpf headers:
#   sudo apt install clang-18 llvm-18 libbpf-dev
set -eu
cd "$(dirname "$0")"
OUT=${1:-.}
for arch in x86:x86_64 arm64:aarch64; do
    clang-18 -g -O2 -target bpf -mcpu=v2 -Wall -Wno-logical-op-parentheses \
        -D__TARGET_ARCH_"${arch%%:*}" -fdebug-prefix-map="$PWD"=. \
        -I/usr/include -c connections.bpf.c -o "$OUT/connections.${arch##*:}.o"
    llvm-strip-18 -g "$OUT/connections.${arch##*:}.o"
done
