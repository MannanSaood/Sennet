# Find out who killed your connection

`connection reset by peer` says what happened, not who did it. Sennet records how TCP connections end,
inside the Linux kernel, and tells you the cause, the evidence and the fix. If it cannot prove it, it
says so.

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh
sudo sennet watch
```

No account, no API key and no server. Nothing leaves the machine.

You need Linux 5.8 or newer with BTF, on x86-64 or ARM64, and root to record.

## Where to go next

- [Connection failures](connection-failures.md): use it, read a verdict, know its limits
- [Installation](install.md): the background service, specific versions, removal
- [How it works](architecture.md): from the kernel to a verdict
- [Contributing](contributing.md): build it and run the failure lab

Sennet also has an [optional self-hosted platform](platform.md) for traces, logs and metrics. You do not
need it for connection failures.
