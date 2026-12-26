# Install Sennet

On Linux 5.8 or newer, x86-64 or ARM64:

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh
```

This installs one program at `/usr/local/bin/sennet`. There is no account, API key or server to set up.

| Requirement | Detail |
|---|---|
| System | Linux 5.8 or newer with BTF, x86-64 or ARM64 |
| Permission | Root to install and record |
| Firewall drops | Linux 5.17 or newer |
| `--service` | systemd |

## Options

Pass options after `sh -s --`:

| Option | Effect |
|---|---|
| `--service` | Also record connection failures continuously |
| `--version X.Y.Z` | Install a specific release |
| `--binary PATH` | Install a local build instead of downloading |
| `--uninstall` | Remove the command and service; recordings stay in `/var/lib/sennet` |

For example, to keep recording in the background and look back later:

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh -s -- --service
sudo sennet why --since 1h
```

Next: [record and compare connection failures](/docs/connection-failures).

## The optional platform

The server and web workspace are installed separately. See the [platform quickstart](/docs/quickstart).
