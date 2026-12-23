//! `sennet record` and `sennet watch`: live connection history from eBPF.

pub fn print_help() {
    println!("sennet record - record how TCP connections end (no payloads)");
    println!("sennet watch  - explain failures as they happen");
    println!();
    println!("USAGE:");
    println!("    sudo sennet record [-o FILE] [--duration 10m] [--max-mb 100] [--netns NS]");
    println!("    sudo sennet watch [--idle-timeout SEC] [--netns NS]");
    println!();
    println!("    -o, --output <FILE>  Default: ./sennet-<hostname>.jsonl");
    println!("    --duration <TIME>    Stop after this long (default: until Ctrl+C)");
    println!("    --max-mb <MB>        Rotate to FILE.1 at this size (default: 100)");
    println!("    --netns <NS>         Only this network namespace: name, path or inode");
    println!();
    println!("Send SIGHUP to 'record' to also write out connections that are still open.");
}

#[cfg(not(target_os = "linux"))]
pub async fn run(_watch: bool, args: &[String]) -> anyhow::Result<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }
    anyhow::bail!("recording needs Linux 5.8+ with BTF; 'sennet why' can read recordings here")
}

#[cfg(target_os = "linux")]
pub use linux::run;

/// Find an enumerator in raw kernel BTF. Drop reason numbers vary by kernel.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn btf_enum_value(btf: &[u8], wanted: &str) -> Option<u32> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(btf.get(at..at + 4)?.try_into().ok()?));
    if btf.get(..2)? != [0x9f, 0xeb] {
        return None;
    }
    let base = u32_at(4)? as usize;
    let (types, types_len) = (base + u32_at(8)? as usize, u32_at(12)? as usize);
    let strings = base + u32_at(16)? as usize;
    let is_wanted = |offset: u32| {
        let start = strings + offset as usize;
        btf.get(start..start + wanted.len() + 1)
            .is_some_and(|s| s[wanted.len()] == 0 && &s[..wanted.len()] == wanted.as_bytes())
    };
    let mut at = types;
    while at < types + types_len {
        let info = u32_at(at + 4)?;
        let count = (info & 0xffff) as usize;
        at += 12;
        at += match (info >> 24) & 0x1f {
            6 => {
                for i in 0..count {
                    if is_wanted(u32_at(at + i * 8)?) {
                        return u32_at(at + i * 8 + 4);
                    }
                }
                count * 8
            }
            1 | 14 | 17 => 4,
            3 => 12,
            4 | 5 | 15 | 19 => count * 12,
            13 => count * 8,
            _ => 0,
        };
    }
    None
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::File;
    use std::io::{BufWriter, Write};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    use std::time::Duration;

    use anyhow::{bail, Context, Result};
    use aya::maps::{HashMap as BpfHashMap, MapData, PerCpuArray, RingBuf};
    use aya::programs::{KProbe, RawTracePoint};
    use aya::{Bpf, BpfLoader};
    use tokio::signal::unix::{signal, SignalKind};

    use crate::recording::{
        Checkpoint, Connection, Event, Header, Kind, Line, Packet, PacketKind, Recording, FORMAT,
    };
    use crate::why;

    const SEC: u64 = 1_000_000_000;

    #[cfg(target_arch = "x86_64")]
    static PROBES: &[u8] =
        aya::include_bytes_aligned!("../connection-probes/connections.x86_64.o");
    #[cfg(target_arch = "aarch64")]
    static PROBES: &[u8] =
        aya::include_bytes_aligned!("../connection-probes/connections.aarch64.o");

    // Mirrors connections.bpf.c.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawEvent {
        first_ns: u64,
        last_ns: u64,
        bytes: u32,
        count: u16,
        kind: u8,
        detail: u8,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawConn {
        created_ns: u64,
        established_ns: u64,
        ended_ns: u64,
        activity_ns: u64,
        local_seq: u32,
        remote_seq: u32,
        laddr: [u8; 16],
        raddr: [u8; 16],
        lport: u16,
        rport: u16,
        family: u16,
        inbound: u8,
        finished: u8,
        pid: u32,
        netns: u32,
        comm: [u8; 16],
        total: u32,
        _pad: u32,
        events: [RawEvent; 16],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawPacket {
        ts_ns: u64,
        saddr: [u8; 16],
        daddr: [u8; 16],
        sport: u16,
        dport: u16,
        family: u16,
        kind: u8,
        syn: u8,
        seq: u32,
        netns: u32,
    }

    const _: () = assert!(std::mem::size_of::<RawConn>() == 496);
    const _: () = assert!(std::mem::size_of::<RawPacket>() == 56);

    // SAFETY: plain integers without padding; every bit pattern is valid.
    unsafe impl aya::Pod for RawConn {}

    fn address(family: u16, ip: &[u8; 16], port: u16) -> SocketAddr {
        let ip = if family == 2 {
            IpAddr::V4(Ipv4Addr::new(ip[0], ip[1], ip[2], ip[3]))
        } else {
            // Dual-stack sockets carry IPv4 peers as mapped addresses.
            IpAddr::V6(Ipv6Addr::from(*ip)).to_canonical()
        };
        SocketAddr::new(ip, port)
    }

    fn clock(id: libc::clockid_t) -> i128 {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: `t` is a valid timespec for the duration of the call.
        unsafe { libc::clock_gettime(id, &mut t) };
        i128::from(t.tv_sec) * i128::from(SEC) + i128::from(t.tv_nsec)
    }

    fn wall(monotonic: u64) -> u64 {
        // Sampled per call so that clock corrections are followed.
        let offset = clock(libc::CLOCK_REALTIME) - clock(libc::CLOCK_MONOTONIC);
        (i128::from(monotonic) + offset).max(0) as u64
    }

    fn now() -> u64 {
        clock(libc::CLOCK_REALTIME) as u64
    }

    impl RawConn {
        fn decode(&self) -> Option<Connection> {
            if self.family == 0 {
                return None; // closed before it was ever bound to an address
            }
            let total = self.total as usize;
            let order = (total.saturating_sub(16)..total).map(|i| self.events[i % 16]);
            let refused_by_reset = order.clone().any(|e| e.kind == 9);
            let mut events: Vec<Event> = order
                .filter_map(|e| {
                    let kind = match e.kind {
                        1 => Kind::DataSent { bytes: e.bytes },
                        2 => Kind::DataReceived { bytes: e.bytes },
                        3 => Kind::Retransmit { bytes: e.bytes, count: e.count, syn: e.detail & 1 != 0 },
                        4 => Kind::Silence,
                        5 => Kind::FinReceived,
                        6 => Kind::LocalClose { sending_only: e.detail != 0 },
                        7 => Kind::ProcessExited { signal: (e.detail != 0).then_some(e.detail) },
                        8 => Kind::ResetSent,
                        9 => Kind::ResetReceived,
                        10 => Kind::TimedOut,
                        11 => Kind::Unreachable,
                        12 if !refused_by_reset => Kind::GaveUp,
                        13 if !refused_by_reset => Kind::IcmpRefused,
                        _ => return None,
                    };
                    let until_ns = (e.last_ns > e.first_ns).then(|| wall(e.last_ns));
                    Some(Event { ts_ns: wall(e.first_ns), until_ns, kind })
                })
                .collect();
            events.sort_by_key(|e| e.end());
            let time = |t: u64| (t != 0).then(|| wall(t));
            let name = String::from_utf8_lossy(&self.comm);
            let name = name.trim_end_matches('\0');
            Some(Connection {
                id: format!("{:x}-{}-{}", self.created_ns, self.lport, self.rport),
                local: address(self.family, &self.laddr, self.lport),
                remote: address(self.family, &self.raddr, self.rport),
                inbound: self.inbound != 0,
                process: (!name.is_empty()).then(|| name.to_string()),
                pid: (self.pid != 0).then_some(self.pid),
                netns: self.netns,
                created_ns: wall(self.created_ns),
                established_ns: time(self.established_ns),
                ended_ns: time(self.ended_ns),
                local_seq: (self.local_seq != 0).then_some(self.local_seq),
                remote_seq: (self.established_ns != 0).then_some(self.remote_seq),
                events,
            })
        }
    }

    impl RawPacket {
        fn decode(&self) -> Option<Packet> {
            Some(Packet {
                ts_ns: wall(self.ts_ns),
                src: address(self.family, &self.saddr, self.sport),
                dst: address(self.family, &self.daddr, self.dport),
                seq: self.seq,
                syn: self.syn != 0,
                netns: self.netns,
                kind: match self.kind {
                    1 => PacketKind::FirewallDrop,
                    2 => PacketKind::AcceptQueueFull,
                    3 => PacketKind::ResetNoSocket,
                    _ => return None,
                },
            })
        }
    }

    struct Recorder {
        output: RingBuf<MapData>,
        connections: BpfHashMap<MapData, u64, RawConn>,
        lost: PerCpuArray<MapData, u64>,
        netns: Option<u32>,
        sees_firewall_drops: bool,
        _bpf: Bpf,
    }

    impl Recorder {
        fn start(netns: Option<u32>) -> Result<Self> {
            // SAFETY: trivially safe libc calls.
            if unsafe { libc::geteuid() } != 0 {
                bail!("recording needs root: run it with sudo");
            }
            let btf = std::fs::read("/sys/kernel/btf/vmlinux")
                .context("this kernel has no BTF type information (/sys/kernel/btf/vmlinux)")?;
            // Kernels before 5.11 charge BPF maps to this limit.
            let unlimited =
                libc::rlimit { rlim_cur: libc::RLIM_INFINITY, rlim_max: libc::RLIM_INFINITY };
            unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &unlimited) };

            let reason = super::btf_enum_value(&btf, "SKB_DROP_REASON_NETFILTER_DROP");
            let no_socket = super::btf_enum_value(&btf, "SKB_DROP_REASON_NO_SOCKET");
            let mut bpf = BpfLoader::new()
                .set_global("NETFILTER_DROP_REASON", &reason.unwrap_or(0), true)
                .set_global("NO_SOCKET_DROP_REASON", &no_socket.unwrap_or(0), true)
                .load(PROBES)
                .context("cannot load the connection probes")?;

            for (program, tracepoint) in [
                ("on_state", "inet_sock_set_state"),
                ("on_destroy", "tcp_destroy_sock"),
                ("on_receive", "tcp_probe"),
                ("on_retransmit", "tcp_retransmit_skb"),
                ("on_reset_received", "tcp_receive_reset"),
                ("on_reset_sent", "tcp_send_reset"),
            ] {
                attach_tracepoint(&mut bpf, program, tracepoint)?;
            }
            for (program, function) in
                [("on_send", "tcp_sendmsg"), ("on_connection_request", "tcp_conn_request")]
            {
                let p: &mut KProbe =
                    bpf.program_mut(program).context("missing probe")?.try_into()?;
                p.load().with_context(|| format!("the kernel rejected probe {program}"))?;
                p.attach(function, 0).with_context(|| format!("cannot attach to {function}"))?;
            }
            // Without drop reasons (before 5.17) verdicts must not rely on their absence.
            let sees_firewall_drops =
                reason.is_some() && attach_tracepoint(&mut bpf, "on_drop", "kfree_skb").is_ok();

            let take = |bpf: &mut Bpf, name: &str| {
                bpf.take_map(name).with_context(|| format!("missing map {name}"))
            };
            Ok(Self {
                output: RingBuf::try_from(take(&mut bpf, "OUTPUT")?)?,
                connections: BpfHashMap::try_from(take(&mut bpf, "CONNS")?)?,
                lost: PerCpuArray::try_from(take(&mut bpf, "LOST")?)?,
                netns,
                sees_firewall_drops,
                _bpf: bpf,
            })
        }

        fn header(&self) -> Line {
            let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
            Line::Header(Header {
                format: FORMAT,
                host: host.trim().to_string(),
                started_ns: now(),
                sees_firewall_drops: self.sees_firewall_drops,
            })
        }

        /// `lost` is relative to `base`, the count when the current run began.
        fn checkpoint(&self, base: u64) -> Line {
            Line::Checkpoint(Checkpoint { ts_ns: now(), lost: self.lost() - base })
        }

        fn lost(&self) -> u64 {
            self.lost.get(&0, 0).map_or(0, |v| v.iter().sum())
        }

        fn wanted(&self, netns: u32) -> bool {
            self.netns.map_or(true, |n| n == netns)
        }

        fn drain(&mut self, mut sink: impl FnMut(Line) -> Result<()>) -> Result<()> {
            loop {
                let line = {
                    let Some(item) = self.output.next() else { return Ok(()) };
                    // SAFETY: lengths are checked; both types accept any bit pattern.
                    match item.len() {
                        n if n == std::mem::size_of::<RawConn>() => {
                            let raw: RawConn =
                                unsafe { std::ptr::read_unaligned(item.as_ptr().cast()) };
                            raw.decode().map(Line::Connection)
                        }
                        n if n == std::mem::size_of::<RawPacket>() => {
                            let raw: RawPacket =
                                unsafe { std::ptr::read_unaligned(item.as_ptr().cast()) };
                            raw.decode().map(Line::Packet)
                        }
                        n => bail!("unexpected {n}-byte record from the kernel"),
                    }
                };
                match line {
                    Some(l @ Line::Connection(Connection { netns, .. }))
                    | Some(l @ Line::Packet(Packet { netns, .. }))
                        if self.wanted(netns) =>
                    {
                        sink(l)?
                    }
                    _ => {}
                }
            }
        }

        /// Connections that are still open.
        fn open_connections(&self) -> Vec<Connection> {
            self.connections
                .iter()
                .filter_map(|entry| entry.ok()?.1.decode())
                .filter(|c| c.ended_ns.is_none() && self.wanted(c.netns))
                .collect()
        }
    }

    fn attach_tracepoint(bpf: &mut Bpf, program: &str, tracepoint: &str) -> Result<()> {
        let p: &mut RawTracePoint =
            bpf.program_mut(program).context("missing probe")?.try_into()?;
        p.load().with_context(|| format!("the kernel rejected probe {program}"))?;
        p.attach(tracepoint).with_context(|| format!("cannot attach to {tracepoint}"))?;
        Ok(())
    }

    fn parse_netns(text: &str) -> Result<u32> {
        use std::os::unix::fs::MetadataExt;
        if let Ok(inode) = text.parse() {
            return Ok(inode);
        }
        let path =
            if text.contains('/') { text.to_string() } else { format!("/run/netns/{text}") };
        let meta = std::fs::metadata(&path).with_context(|| format!("no namespace at {path}"))?;
        Ok(meta.ino() as u32)
    }

    struct Output {
        path: String,
        file: BufWriter<File>,
        written: u64,
        limit: u64,
        lost_base: u64,
    }

    impl Output {
        fn open(path: &str) -> Result<BufWriter<File>> {
            use std::os::unix::fs::OpenOptionsExt;
            // Recordings name hosts and processes, so keep them private.
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .open(path)
                .with_context(|| format!("cannot write {path}"))?;
            Ok(BufWriter::new(file))
        }

        fn write(&mut self, line: &Line) -> Result<()> {
            let mut text = serde_json::to_vec(line)?;
            text.push(b'\n');
            self.written += text.len() as u64;
            self.file.write_all(&text).with_context(|| format!("cannot write {}", self.path))
        }

        /// End the file with a checkpoint and continue in a new one if it is full.
        fn checkpoint(&mut self, recorder: &Recorder) -> Result<()> {
            self.write(&recorder.checkpoint(self.lost_base))?;
            self.file.flush().with_context(|| format!("cannot write {}", self.path))?;
            if self.written >= self.limit {
                std::fs::rename(&self.path, format!("{}.1", self.path))?;
                self.file = Self::open(&self.path)?;
                self.written = 0;
                self.lost_base = recorder.lost();
                self.write(&recorder.header())?;
            }
            Ok(())
        }
    }

    pub async fn run(watch: bool, args: &[String]) -> Result<()> {
        let (mut output, mut duration, mut max_mb) = (None, None, 100u64);
        let (mut netns, mut idle) = (None, None);
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            let mut value = || it.next().with_context(|| format!("{arg} requires a value"));
            match arg.as_str() {
                "-h" | "--help" => {
                    super::print_help();
                    return Ok(());
                }
                "-o" | "--output" if !watch => output = Some(value()?.clone()),
                "--max-mb" if !watch => max_mb = value()?.parse().context("invalid --max-mb")?,
                "--duration" => duration = Some(why::parse_duration(value()?)?),
                "--idle-timeout" if watch => idle = Some(why::parse_duration(value()?)?),
                "--netns" => netns = Some(parse_netns(value()?)?),
                a => bail!("unknown option: {a}"),
            }
        }
        let deadline = tokio::time::Instant::now()
            + Duration::from_secs(duration.unwrap_or(u64::from(u32::MAX)));
        let recorder = Recorder::start(netns)?;
        if !recorder.sees_firewall_drops {
            eprintln!("Note: this kernel does not report firewall drops (needs 5.17+).");
        }
        if watch {
            watch_loop(recorder, deadline, idle).await
        } else {
            let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
            let path = output.unwrap_or_else(|| format!("sennet-{}.jsonl", host.trim()));
            record_loop(recorder, deadline, path, max_mb.max(1) << 20).await
        }
    }

    async fn record_loop(
        mut recorder: Recorder,
        deadline: tokio::time::Instant,
        path: String,
        limit: u64,
    ) -> Result<()> {
        let file = Output::open(&path)?;
        let written = file.get_ref().metadata()?.len();
        let mut out = Output { path, file, written, limit, lost_base: 0 };
        out.write(&recorder.header())?;
        out.checkpoint(&recorder)?;
        eprintln!("Recording to {} (Ctrl+C to stop).", out.path);

        let mut interrupt = signal(SignalKind::interrupt())?;
        let mut terminate = signal(SignalKind::terminate())?;
        let mut hangup = signal(SignalKind::hangup())?;
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        let mut checkpoint = tokio::time::interval(Duration::from_secs(10));
        loop {
            let (stop, snapshot, mark) = tokio::select! {
                _ = tick.tick() => (false, false, false),
                _ = checkpoint.tick() => (false, false, true),
                _ = hangup.recv() => (false, true, true),
                _ = interrupt.recv() => (true, true, true),
                _ = terminate.recv() => (true, true, true),
                _ = tokio::time::sleep_until(deadline) => (true, true, true),
            };
            recorder.drain(|line| out.write(&line))?;
            if snapshot {
                for c in recorder.open_connections() {
                    out.write(&Line::Connection(c))?;
                }
            }
            if mark || out.written >= out.limit {
                out.checkpoint(&recorder)?;
            }
            // Someone may run `sennet why` right after a failure.
            out.file.flush().with_context(|| format!("cannot write {}", out.path))?;
            if stop {
                eprintln!("Saved {}. Next: sennet why {}", out.path, out.path);
                return Ok(());
            }
        }
    }

    async fn watch_loop(
        mut recorder: Recorder,
        deadline: tokio::time::Instant,
        idle: Option<u64>,
    ) -> Result<()> {
        let mut history = Recording::default();
        history.push(recorder.header())?;
        eprintln!("Watching for failed connections (Ctrl+C to stop).\n");
        let mut interrupt = signal(SignalKind::interrupt())?;
        let mut terminate = signal(SignalKind::terminate())?;
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        let mut reported_until = now();
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = interrupt.recv() => return Ok(()),
                _ = terminate.recv() => return Ok(()),
                _ = tokio::time::sleep_until(deadline) => return Ok(()),
            }
            let mut fresh = false;
            recorder.drain(|line| {
                fresh = true;
                history.push(line)
            })?;
            // Leave a second for the other end of a local connection to report.
            let until = now().saturating_sub(SEC);
            if fresh || history.connections.iter().any(|c| c.ended_ns > Some(reported_until)) {
                for c in recorder.open_connections() {
                    history.push(Line::Connection(c))?;
                }
                history.push(recorder.checkpoint(0))?;
                for v in why::analyze(&history, None, idle) {
                    if v.failed_at_ns > reported_until && v.failed_at_ns <= until {
                        why::print_verdict(&v, 0);
                    }
                }
            }
            reported_until = until;
            history.prune(until.saturating_sub(300 * SEC));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::btf_enum_value;

    #[test]
    fn finds_an_enumerator_in_btf() {
        let strings = b"\0int\0reason\0OTHER\0WANTED\0WANTED_TOO\0";
        let mut types: Vec<u32> = vec![1, 1 << 24, 4, 32]; // int
        types.extend([5, 6 << 24 | 3, 4, 12, 7, 25, 9, 18, 8]); // enum of three
        let types: Vec<u8> = types.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut btf = vec![0x9f, 0xeb, 1, 0];
        for v in [24u32, 0, types.len() as u32, types.len() as u32, strings.len() as u32] {
            btf.extend(v.to_le_bytes());
        }
        btf.extend(&types);
        btf.extend(strings);
        assert_eq!(btf_enum_value(&btf, "WANTED"), Some(8));
        assert_eq!(btf_enum_value(&btf, "OTHER"), Some(7));
        assert_eq!(btf_enum_value(&btf, "MISSING"), None);
        assert_eq!(btf_enum_value(&btf[..40], "WANTED"), None);
        assert_eq!(btf_enum_value(b"junk", "WANTED"), None);
    }
}
