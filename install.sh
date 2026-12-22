#!/bin/sh
# Install the sennet command.
#   curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh
# Options (after "sh -s --"):
#   --service         also record connection failures continuously
#   --version X.Y.Z   install a specific release
#   --binary PATH     install a local build instead of downloading
#   --uninstall       remove the command and the service; recordings are kept
set -eu

REPO=MannanSaood/Sennet
BIN=/usr/local/bin/sennet
UNIT=/etc/systemd/system/sennet-recorder.service
VERSION='' SERVICE=false BINARY='' UNINSTALL=false

fail() { echo "error: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case $1 in
        --service) SERVICE=true ;;
        --uninstall) UNINSTALL=true ;;
        --version) [ $# -gt 1 ] || fail "--version needs a value"; VERSION=${2#v}; shift ;;
        --binary) [ $# -gt 1 ] || fail "--binary needs a path"; BINARY=$2; shift ;;
        -h|--help) sed -n '2,8s/^# \{0,1\}//p' "$0" 2>/dev/null || true; exit 0 ;;
        *) fail "unknown option: $1" ;;
    esac
    shift
done

[ "$(uname -s)" = Linux ] || fail "sennet records on Linux only"
[ "$(id -u)" -eq 0 ] || fail "run this as root (use sudo)"

if $UNINSTALL; then
    if [ -f "$UNIT" ]; then
        systemctl disable --now sennet-recorder.service || true
        rm -f "$UNIT"
        systemctl daemon-reload
    fi
    rm -f "$BIN"
    echo "Removed sennet. Recordings remain in /var/lib/sennet."
    exit 0
fi

case $(uname -m) in
    x86_64|amd64) ASSET=sennet-linux-amd64 ;;
    aarch64|arm64) ASSET=sennet-linux-arm64 ;;
    *) fail "unsupported architecture: $(uname -m)" ;;
esac
if $SERVICE && ! command -v systemctl >/dev/null; then
    fail "--service needs systemd; run 'sennet record' under your own supervisor instead"
fi

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

if [ -n "$BINARY" ]; then
    cp "$BINARY" "$WORK/$ASSET"
else
    if [ -z "$VERSION" ]; then
        VERSION=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" |
            sed -n 's/.*"tag_name": *"v\([^"]*\)".*/\1/p')
        [ -n "$VERSION" ] || fail "cannot find the latest release; pass --version"
    fi
    BASE=https://github.com/$REPO/releases/download/v$VERSION
    echo "Downloading sennet $VERSION"
    curl -fsSL -o "$WORK/$ASSET" "$BASE/$ASSET" || fail "cannot download $BASE/$ASSET"
    curl -fsSL -o "$WORK/checksums.txt" "$BASE/checksums.txt" || fail "cannot download checksums"
    (cd "$WORK" && grep " \*\{0,1\}$ASSET\$" checksums.txt | sha256sum -c - >/dev/null) ||
        fail "the checksum does not match; nothing was installed"
fi

install -m 0755 "$WORK/$ASSET" "$BIN.new"
"$BIN.new" version >/dev/null || { rm -f "$BIN.new"; fail "the binary does not run here"; }
mv -f "$BIN.new" "$BIN"
echo "Installed $("$BIN" version) to $BIN"

[ -r /sys/kernel/btf/vmlinux ] ||
    echo "warning: this kernel has no BTF, so it cannot record. 'sennet why' still works." >&2

if $SERVICE; then
    cat > "$UNIT" <<'EOS'
[Unit]
Description=Sennet connection failure recorder
Documentation=https://github.com/MannanSaood/Sennet

[Service]
ExecStart=/usr/local/bin/sennet record -o /var/lib/sennet/connections.jsonl --max-mb 100
# "systemctl reload" also writes out connections that are still open.
ExecReload=/bin/kill -HUP $MAINPID
Restart=on-failure
RestartSec=10
StateDirectory=sennet
StateDirectoryMode=0750
CapabilityBoundingSet=CAP_BPF CAP_PERFMON CAP_NET_ADMIN CAP_SYS_ADMIN CAP_SYS_RESOURCE
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
PrivateNetwork=true
RestrictAddressFamilies=AF_UNIX
MemoryMax=512M

[Install]
WantedBy=multi-user.target
EOS
    systemctl daemon-reload
    systemctl enable sennet-recorder.service
    systemctl restart sennet-recorder.service
    echo "Recording connection failures. Ask what happened with: sudo sennet why"
else
    echo "Try it: sudo sennet watch"
fi
