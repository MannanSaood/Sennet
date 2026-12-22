//! `sennet why`: explain who ended a TCP connection, and how sure we are.
//!
//! The engine is pure: it reads recordings and returns verdicts. It never turns
//! missing evidence into a conclusion. "The other server did not do this" is
//! only claimed when that server's recording covers the whole connection.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;

use anyhow::{bail, Context, Result};
use colored::Colorize;
use serde::Serialize;

use crate::recording::{Connection, Kind, Packet, PacketKind, Recording};

pub const DEFAULT_RECORDING: &str = "/var/lib/sennet/connections.jsonl";

const SEC: u64 = 1_000_000_000;
/// Azure Load Balancer's default idle timeout, the shortest we recognise.
const AZURE_IDLE_SECS: u64 = 240;
/// AWS NAT gateway and Network Load Balancer default idle timeout.
const AWS_IDLE_SECS: u64 = 350;
/// A reset this soon after a silence ends is tied to that silence.
const WAKE_WINDOW: u64 = 5 * SEC;
/// Allowance for clock differences between two servers.
const CLOCK_SLACK: u64 = 2 * SEC;
/// Segments at least this large are candidates for a packet-size blackhole.
const LARGE_SEGMENT: u32 = 1200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Proven,
    Likely,
    Unproven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    LocalReset,
    LocalProcessExited,
    RemoteReset,
    RemoteProcessExited,
    ClosedConnectionReused,
    IdleTimeoutOnPath,
    ResetOnPath,
    ConnectionRefused,
    LocalFirewall,
    RemoteFirewall,
    AcceptQueueFull,
    PacketTooLargeForPath,
    DestinationUnreachable,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verdict {
    pub connection: String,
    pub failed_at_ns: u64,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub inbound: bool,
    pub process: Option<String>,
    pub cause: Cause,
    pub confidence: Confidence,
    pub summary: String,
    pub evidence: Vec<String>,
    pub next_step: String,
}

impl Connection {
    fn has(&self, kind: &Kind) -> bool {
        self.events.iter().any(|e| e.kind == *kind)
    }

    /// The observation that ended the connection abnormally, if any.
    fn failure(&self) -> Option<usize> {
        let find = |f: &dyn Fn(&Kind) -> bool| self.events.iter().position(|e| f(&e.kind));
        // Keepalive failure sends a reset and then times out; the timeout is the story.
        if let Some(i) = find(&|k| matches!(k, Kind::TimedOut | Kind::Unreachable)) {
            return Some(i);
        }
        if let Some(i) = find(&|k| matches!(k, Kind::ResetSent | Kind::ResetReceived)) {
            // Harmless: we had already finished, or the other side had and we reset to close.
            let harmless = self.events[..i].iter().any(|e| {
                e.kind == Kind::LocalClose { sending_only: false }
                    || (e.kind == Kind::FinReceived && self.events[i].kind == Kind::ResetSent)
            });
            return (!harmless).then_some(i);
        }
        if let Some(i) = find(&|k| *k == Kind::IcmpRefused) {
            return Some(i);
        }
        // Clients race IPv4 against IPv6 and abandon the loser within a second.
        // Only an attempt that had to be resent is worth reporting.
        find(&|k| *k == Kind::GaveUp).filter(|_| self.resent() > 0)
    }

    fn resent(&self) -> u32 {
        self.events
            .iter()
            .map(|e| match e.kind {
                Kind::Retransmit { count, .. } => u32::from(count),
                _ => 0,
            })
            .sum()
    }

    fn exit(&self) -> Option<Option<u8>> {
        self.events.iter().find_map(|e| match e.kind {
            Kind::ProcessExited { signal } => Some(signal),
            _ => None,
        })
    }

    fn describe_exit(&self, signal: Option<u8>) -> String {
        let name = self.process.as_deref().unwrap_or("unknown");
        match signal {
            Some(9) => format!("process '{name}' was killed (SIGKILL)"),
            Some(s) => format!("process '{name}' was killed by signal {s}"),
            None => format!("process '{name}' exited"),
        }
    }

    /// Length in seconds of a silence that nothing was received after.
    fn unanswered_silence(&self, index: usize, reset: bool) -> u64 {
        let at = self.events[index].ts_ns;
        let before = &self.events[..index];
        let Some(i) = before.iter().rposition(|e| e.kind == Kind::Silence) else { return 0 };
        let answered =
            before[i..].iter().any(|e| matches!(e.kind, Kind::DataReceived { .. }));
        let stale = reset && at.saturating_sub(before[i].end()) > WAKE_WINDOW;
        if answered || stale {
            return 0;
        }
        (before[i].end() - before[i].ts_ns) / SEC
    }

    /// Small data got through, but only large segments kept being resent.
    fn looks_like_size_blackhole(&self, index: usize) -> bool {
        let before = &self.events[..index];
        let (mut large_resent, mut small_resent) = (0, 0);
        for e in before {
            if let Kind::Retransmit { bytes, count, .. } = e.kind {
                if bytes < LARGE_SEGMENT {
                    small_resent += count;
                } else {
                    large_resent += count;
                }
            }
        }
        let small = before
            .iter()
            .position(|e| matches!(e.kind, Kind::DataSent { bytes } if bytes < LARGE_SEGMENT));
        let answered = small.is_some_and(|i| {
            before[i..].iter().any(|e| matches!(e.kind, Kind::DataReceived { .. }))
        });
        // The short tail of a large message may be resent once or twice as a probe.
        answered && large_resent >= 3 && small_resent <= 2
    }
}

/// Lookup tables over one recording.
struct Index<'a> {
    recording: &'a Recording,
    by_seq: HashMap<(u32, u32), Vec<&'a Connection>>,
    by_address: HashMap<(SocketAddr, SocketAddr), Vec<&'a Connection>>,
    packets: HashMap<(SocketAddr, SocketAddr), Vec<&'a Packet>>,
    syns: HashMap<u32, Vec<&'a Packet>>,
}

impl<'a> Index<'a> {
    fn new(recording: &'a Recording) -> Self {
        let mut index = Self {
            recording,
            by_seq: HashMap::new(),
            by_address: HashMap::new(),
            packets: HashMap::new(),
            syns: HashMap::new(),
        };
        for c in &recording.connections {
            if let (Some(l), Some(r)) = (c.local_seq, c.remote_seq) {
                index.by_seq.entry((l, r)).or_default().push(c);
            }
            index.by_address.entry((c.local, c.remote)).or_default().push(c);
        }
        for p in &recording.packets {
            index.packets.entry((p.src, p.dst)).or_default().push(p);
            if p.syn {
                index.syns.entry(p.seq).or_default().push(p);
            }
        }
        index
    }

    /// The other end of `c`. Sequence numbers identify it even when addresses
    /// were translated or a port was reused. Anything ambiguous is no match.
    fn other_end(&self, c: &Connection) -> Result<&'a Connection, String> {
        let host = &self.recording.host;
        let mut found: Vec<&Connection> = Vec::new();
        if let (Some(l), Some(r)) = (c.local_seq, c.remote_seq) {
            found.extend(self.by_seq.get(&(r, l)).into_iter().flatten());
        }
        if found.is_empty() {
            let known = c.local_seq.is_some() && c.remote_seq.is_some();
            let end = c.ended_ns.unwrap_or(u64::MAX);
            found.extend(self.by_address.get(&(c.remote, c.local)).into_iter().flatten().filter(
                |p| {
                    let comparable = known && p.local_seq.is_some() && p.remote_seq.is_some();
                    !comparable
                        && p.created_ns <= end.saturating_add(CLOCK_SLACK)
                        && p.ended_ns.unwrap_or(u64::MAX).saturating_add(CLOCK_SLACK)
                            >= c.created_ns
                },
            ));
        }
        found.retain(|p| p.id != c.id || p.local != c.local);
        match found.as_slice() {
            [one] => Ok(one),
            [] => Err(format!("'{host}' has no record of this connection")),
            _ => Err(format!("'{host}' has several possible matches for this connection")),
        }
    }

    /// Packets of `c` seen by this host around the failure.
    fn packets(&self, c: &Connection, other: Option<&Connection>, at: u64) -> Vec<&'a Packet> {
        let mut found = Vec::new();
        for (a, b) in [Some(c), other].into_iter().flatten().map(|c| (c.local, c.remote)) {
            for key in [(a, b), (b, a)] {
                found.extend(self.packets.get(&key).into_iter().flatten().copied());
            }
        }
        if c.established_ns.is_none() {
            if let Some(seq) = c.local_seq {
                let syns = self.syns.get(&seq.wrapping_sub(1)).into_iter().flatten();
                found.extend(syns.copied());
            }
        }
        // Only what followed the last successful receive can explain the end.
        let healthy = c
            .events
            .iter()
            .rev()
            .find(|e| matches!(e.kind, Kind::DataReceived { .. }))
            .map_or(c.created_ns, |e| e.end());
        found.retain(|p| {
            p.ts_ns + CLOCK_SLACK >= healthy && p.ts_ns <= at.saturating_add(CLOCK_SLACK)
        });
        found
    }
}

struct Other<'a> {
    host: String,
    connection: Option<&'a Connection>,
    packets: Vec<&'a Packet>,
    /// The recording covers this connection from opening until past the failure.
    complete: bool,
    /// Why there is no matching connection.
    missing: Option<String>,
}

fn look_up<'a>(index: &Index<'a>, c: &Connection, at: u64, same_host: bool) -> Other<'a> {
    let r = index.recording;
    let (connection, missing) = match index.other_end(c) {
        Ok(p) => (Some(p), None),
        Err(why) => (None, Some(why)),
    };
    let complete = connection.is_some_and(|p| {
        // If it had already gone away, a later reset may not be tied to it.
        let still_there = p.has(&Kind::ResetReceived)
            || p.ended_ns.map_or(true, |t| t > at.saturating_add(CLOCK_SLACK));
        p.established_ns.is_some()
            && still_there
            && r.sees_firewall_drops
            && r.covers_until() >= at
            && r.lost_during(p.created_ns, at) == 0
    });
    Other {
        host: if same_host { "the same host".into() } else { format!("'{}'", r.host) },
        packets: index.packets(c, connection, at),
        connection,
        complete,
        missing: if same_host { None } else { missing },
    }
}

struct Finding {
    cause: Cause,
    confidence: Confidence,
    summary: String,
    evidence: Vec<String>,
    next_step: String,
}

fn finding(
    cause: Cause,
    confidence: Confidence,
    summary: impl Into<String>,
    evidence: Vec<String>,
    next_step: impl Into<String>,
) -> Finding {
    Finding { cause, confidence, summary: summary.into(), evidence, next_step: next_step.into() }
}

const IDLE_FIX: &str = "Set TCP keepalive, or the client pool's idle limit, below the shortest idle timeout on the path.";
const RECORD_PEER: &str = "Record on the other server too, then rerun with --peer.";
const EXIT_FIX: &str = "Check why it ended: crash logs, out-of-memory kills, or a deploy.";

struct Case<'a> {
    c: &'a Connection,
    index: usize,
    local_packets: Vec<&'a Packet>,
    other: Option<Other<'a>>,
    idle_limit: Option<u64>,
}

impl Case<'_> {
    fn idle(&self, reset: bool) -> Option<String> {
        let idle = self.c.unanswered_silence(self.index, reset);
        if let Some(limit) = self.idle_limit {
            return (idle >= limit)
                .then(|| format!("the connection was silent for {idle}s; you said the path drops idle connections after {limit}s"));
        }
        match idle {
            AWS_IDLE_SECS.. => Some(format!("the connection was silent for {idle}s, past the 350s AWS NAT/NLB and 240s Azure Load Balancer defaults")),
            AZURE_IDLE_SECS.. => Some(format!("the connection was silent for {idle}s, past the 240s Azure Load Balancer default")),
            _ => None,
        }
    }

    fn missing_evidence(&self) -> String {
        match &self.other {
            None => "no recording from the other server was supplied".into(),
            Some(o) => match &o.missing {
                Some(why) => why.clone(),
                None if o.connection.is_none() => "the other server was not recorded".into(),
                None => format!(
                    "the recording from {} does not cover the whole connection, so it cannot be ruled out",
                    o.host
                ),
            },
        }
    }

    /// Direct sightings of this connection's packets being thrown away.
    fn dropped(&self, evidence: &mut Vec<String>) -> Option<Finding> {
        let local = self.local_packets.iter().map(|p| ("this host".to_string(), true, *p));
        let remote = self
            .other
            .iter()
            .flat_map(|o| o.packets.iter().map(|p| (o.host.clone(), false, *p)));
        for (host, is_local, p) in local.chain(remote) {
            match p.kind {
                PacketKind::AcceptQueueFull => {
                    evidence.push(format!("the kernel on {host} dropped it: the service's accept queue was full"));
                    return Some(finding(
                        Cause::AcceptQueueFull,
                        Confidence::Proven,
                        format!("The service at {} was not accepting connections fast enough", p.dst),
                        std::mem::take(evidence),
                        "Find out why accepts are slow, then raise the listen backlog and net.core.somaxconn.",
                    ));
                }
                PacketKind::FirewallDrop => {
                    evidence.push(format!("the firewall on {host} dropped {} -> {}", p.src, p.dst));
                    return Some(finding(
                        if is_local { Cause::LocalFirewall } else { Cause::RemoteFirewall },
                        Confidence::Proven,
                        format!("The firewall on {host} blocked the connection"),
                        std::mem::take(evidence),
                        format!("Review the firewall rules on {host} for these addresses and ports."),
                    ));
                }
                PacketKind::ResetNoSocket => {}
            }
        }
        None
    }

    fn refused_by(&self) -> Option<String> {
        let hit = |p: &&&Packet| p.kind == PacketKind::ResetNoSocket;
        if let Some(o) = &self.other {
            if o.packets.iter().any(|p| hit(&p)) {
                return Some(o.host.clone());
            }
        }
        self.local_packets.iter().any(|p| hit(&p)).then(|| "this host".to_string())
    }

    fn explain(&self) -> Finding {
        match self.c.events[self.index].kind {
            Kind::ResetSent => self.reset_sent(),
            Kind::ResetReceived => self.reset_received(),
            Kind::IcmpRefused => {
                let mut evidence =
                    vec!["the attempt was rejected by an ICMP error, not a reset".to_string()];
                self.dropped(&mut evidence).unwrap_or_else(|| {
                    finding(
                        Cause::ConnectionRefused,
                        Confidence::Likely,
                        "The connection was rejected, most likely by a firewall rule",
                        evidence,
                        "Look for a REJECT rule on the destination or on the path.",
                    )
                })
            }
            _ => self.no_answer(),
        }
    }

    fn reset_sent(&self) -> Finding {
        let mut evidence = vec!["this host sent the reset".to_string()];
        if let Some(signal) = self.c.exit() {
            evidence.push(self.c.describe_exit(signal));
            return finding(
                Cause::LocalProcessExited,
                Confidence::Proven,
                "A process on this host ended while the connection was open",
                evidence,
                EXIT_FIX,
            );
        }
        finding(
            Cause::LocalReset,
            Confidence::Proven,
            "This host ended the connection",
            evidence,
            "Check local code that closes sockets early, with unread data, or with SO_LINGER 0.",
        )
    }

    fn reset_received(&self) -> Finding {
        let before = &self.c.events[..self.index];
        let opened = self.c.established_ns.is_some();
        let mut evidence = vec!["this host received a reset".to_string()];

        if let Some(f) = self.dropped(&mut evidence) {
            return f;
        }
        let peer = self.other.as_ref().and_then(|o| o.connection.map(|p| (o, p)));
        if let Some((o, p)) = peer {
            if let Some(signal) = p.exit() {
                evidence.push(format!("on {}, {}", o.host, p.describe_exit(signal)));
                return finding(
                    Cause::RemoteProcessExited,
                    Confidence::Proven,
                    format!("A process on {} ended while the connection was open", o.host),
                    evidence,
                    EXIT_FIX,
                );
            }
        }
        if let Some(fin) = before.iter().position(|e| e.kind == Kind::FinReceived) {
            let sent = |e: &crate::recording::Event| matches!(e.kind, Kind::DataSent { .. });
            evidence.push("the other side had already closed the connection".into());
            let (confidence, detail) = if before[fin..].iter().any(sent) {
                (Confidence::Proven, "this host then sent more data on it")
            } else {
                (Confidence::Likely, "this host's last data crossed with that close")
            };
            if confidence == Confidence::Proven || before.iter().any(sent) {
                evidence.push(detail.into());
                return finding(
                    Cause::ClosedConnectionReused,
                    confidence,
                    "This host used a connection the other side had already closed",
                    evidence,
                    "Make the client's idle limit shorter than the server's keep-alive timeout, and retry safe requests.",
                );
            }
        }
        if let Some((o, p)) = peer {
            if p.has(&Kind::ResetSent) {
                evidence.push(format!("{} recorded sending a reset", o.host));
                return finding(
                    Cause::RemoteReset,
                    Confidence::Proven,
                    match &p.process {
                        Some(name) => format!("'{name}' on {} ended the connection", o.host),
                        None => format!("{} ended the connection", o.host),
                    },
                    evidence,
                    format!("Check the application on {} around this time.", o.host),
                );
            }
        }
        if let Some(host) = self.refused_by() {
            return if opened {
                evidence.push(format!("{host} sent it because it no longer had this connection"));
                finding(
                    Cause::RemoteReset,
                    Confidence::Proven,
                    format!("The connection no longer existed on {host}"),
                    evidence,
                    "Check whether the service restarted, or closed the connection first.",
                )
            } else {
                evidence.push(format!("{host} answered that nothing was listening"));
                finding(
                    Cause::ConnectionRefused,
                    Confidence::Proven,
                    format!("Nothing was listening on {}", self.c.remote),
                    evidence,
                    "Start the service, or check its address and port.",
                )
            };
        }
        if let Some((o, p)) = peer.filter(|(o, _)| o.complete) {
            evidence.push(format!("{} recorded the whole connection and never sent a reset", o.host));
            if p.has(&Kind::ResetReceived) {
                evidence.push(format!("{} received a reset too", o.host));
            }
            if let Some(idle) = self.idle(true) {
                evidence.push(idle);
                return finding(
                    Cause::IdleTimeoutOnPath,
                    Confidence::Likely,
                    "A device between the two servers dropped the idle connection",
                    evidence,
                    IDLE_FIX,
                );
            }
            return finding(
                Cause::ResetOnPath,
                Confidence::Proven,
                "Something between the two servers reset the connection",
                evidence,
                "Check load balancers, firewalls and proxies on the path.",
            );
        }
        evidence.push(self.missing_evidence());
        if !opened && self.c.has_started() {
            return finding(
                Cause::ConnectionRefused,
                Confidence::Likely,
                "The connection was refused before it opened",
                evidence,
                "Check that the service is listening on that port and that no firewall rejects it.",
            );
        }
        if let Some(idle) = self.idle(true) {
            evidence.push(idle);
            return finding(
                Cause::IdleTimeoutOnPath,
                Confidence::Likely,
                "A device on the path probably dropped the idle connection",
                evidence,
                format!("{IDLE_FIX} To confirm, record on the other server too."),
            );
        }
        finding(
            Cause::Unknown,
            Confidence::Unproven,
            "Either the other server or a device on the path sent the reset",
            evidence,
            RECORD_PEER,
        )
    }

    fn no_answer(&self) -> Finding {
        let kind = &self.c.events[self.index].kind;
        let opened = !self.c.has_started();
        let resent = self.c.resent();
        let mut evidence = vec![match kind {
            Kind::GaveUp => format!("the application gave up after {resent} unanswered resend(s)"),
            Kind::Unreachable => "the network reported the destination as unreachable".into(),
            _ => format!("the connection timed out after {resent} unanswered resend(s)"),
        }];
        if let Some(f) = self.dropped(&mut evidence) {
            return f;
        }
        if *kind == Kind::Unreachable {
            return finding(
                Cause::DestinationUnreachable,
                Confidence::Proven,
                "There was no working route to the destination",
                evidence,
                "Check that the server is up, then routes, subnets and security rules.",
            );
        }
        if opened && self.c.looks_like_size_blackhole(self.index) {
            evidence.push("small messages got through; only large packets went unanswered".into());
            return finding(
                Cause::PacketTooLargeForPath,
                Confidence::Likely,
                "Large packets are probably being lost on the path",
                evidence,
                "Lower the interface MTU or clamp TCP MSS, and allow ICMP 'fragmentation needed'.",
            );
        }
        if let Some(idle) = opened.then(|| self.idle(false)).flatten() {
            evidence.push(idle);
            evidence.push("nothing answered once it was used again".into());
            return finding(
                Cause::IdleTimeoutOnPath,
                Confidence::Likely,
                "A device on the path probably forgot the idle connection",
                evidence,
                IDLE_FIX,
            );
        }
        evidence.push(self.missing_evidence());
        finding(
            Cause::Unknown,
            Confidence::Unproven,
            if opened {
                "The other side stopped answering; the cause was not observed"
            } else {
                "Nothing answered the connection attempt; the cause was not observed"
            },
            evidence,
            if self.other.is_some() {
                "Check devices between the servers: security groups, routes and load balancers."
            } else {
                RECORD_PEER
            },
        )
    }
}

impl Connection {
    /// True when recording saw the opening attempt but not a completed handshake.
    fn has_started(&self) -> bool {
        self.established_ns.is_none()
            && !self.events.iter().any(|e| {
                matches!(e.kind, Kind::DataSent { .. } | Kind::DataReceived { .. } | Kind::FinReceived)
                    || matches!(e.kind, Kind::Retransmit { syn: false, .. })
            })
    }
}

/// Explain every failed connection. Healthy connections produce no verdict.
/// `idle_limit` is an idle timeout the user knows applies to their path.
pub fn analyze(
    recording: &Recording,
    peer: Option<&Recording>,
    idle_limit: Option<u64>,
) -> Vec<Verdict> {
    let index = Index::new(recording);
    let peer_index = peer.map(Index::new);
    let mut covered: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();

    // The receiving end knows less, so its verdict draws on both. Visit it first
    // and do not report the same failure again from the other end.
    let mut failed: Vec<(&Connection, usize)> =
        recording.connections.iter().filter_map(|c| Some((c, c.failure()?))).collect();
    failed.sort_by_key(|(c, i)| (c.events[*i].kind == Kind::ResetSent, c.events[*i].ts_ns));

    for (c, i) in failed {
        if covered.contains(c.id.as_str()) {
            continue;
        }
        let at = c.events[i].ts_ns;
        let other = match &peer_index {
            Some(p) => Some(look_up(p, c, at, false)),
            None => Some(look_up(&index, c, at, true)).filter(|o| o.connection.is_some()),
        };
        if let (None, Some(p)) = (&peer_index, other.as_ref().and_then(|o| o.connection)) {
            covered.insert(&p.id);
        }
        let case = Case { c, index: i, local_packets: index.packets(c, None, at), other, idle_limit };
        let mut f = case.explain();
        let lost = recording.lost_during(c.created_ns, at);
        if lost > 0 {
            f.evidence.push(format!("this recording lost {lost} observation(s) in that period"));
            // Inferences lean on sequences that the lost data could change.
            if f.confidence == Confidence::Likely {
                f.confidence = Confidence::Unproven;
            }
        }
        out.push(Verdict {
            connection: c.id.clone(),
            failed_at_ns: at,
            local: c.local,
            remote: c.remote,
            inbound: c.inbound,
            process: c.process.clone(),
            cause: f.cause,
            confidence: f.confidence,
            summary: f.summary,
            evidence: f.evidence,
            next_step: f.next_step,
        });
    }
    out.sort_by_key(|v| v.failed_at_ns);
    out
}

pub fn print_verdict(v: &Verdict, similar: usize) {
    let label = match v.confidence {
        Confidence::Proven => "PROVEN".green(),
        Confidence::Likely => "LIKELY".yellow(),
        Confidence::Unproven => "UNPROVEN".red(),
    };
    let time = chrono::DateTime::from_timestamp_nanos(v.failed_at_ns as i64)
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d %H:%M:%S");
    let arrow = if v.inbound { "<-" } else { "->" };
    let process = v.process.as_deref().map(|p| format!("  {p}")).unwrap_or_default();
    println!("{time}{process}  {} {arrow} {}", v.local, v.remote);
    println!("  [{}] {}", label.bold(), v.summary.bold());
    for e in &v.evidence {
        println!("    - {e}");
    }
    println!("  Next: {}", v.next_step);
    if similar > 0 {
        println!("  (+{similar} more with the same cause and service)");
    }
    println!();
}

pub fn print_help() {
    println!("sennet why - explain who ended a TCP connection");
    println!();
    println!("USAGE:");
    println!("    sennet why [RECORDING...] [OPTIONS]");
    println!();
    println!("    RECORDING             From 'sennet record' (default: {DEFAULT_RECORDING})");
    println!("    --peer <RECORDING>    Recording from the other server, to rule it in or out");
    println!("    --port <PORT>         Only connections using this port");
    println!("    --process <NAME>      Only connections owned by this process");
    println!("    --since <DURATION>    Only failures this recent, e.g. 30s, 10m, 2h, 1d");
    println!("    --idle-timeout <SEC>  An idle timeout you know a device on the path applies");
    println!("    --all                 Print every failure instead of grouping repeats");
    println!("    --json                Machine-readable verdicts");
    println!("    --history             Print the last 50 recorded connections as JSON instead,");
    println!("                          including healthy ones");
}

pub fn parse_duration(text: &str) -> Result<u64> {
    let (number, unit) = text.split_at(text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len()));
    let unit = match unit {
        "" | "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        _ => bail!("invalid duration '{text}': use forms like 30s, 10m, 2h, 1d"),
    };
    let number: u64 = number.parse().with_context(|| format!("invalid duration '{text}'"))?;
    number.checked_mul(unit).with_context(|| format!("duration '{text}' is too long"))
}

/// Load recordings, each with the older half that `sennet record` rotated to `<path>.1`.
pub fn load(paths: &[&str]) -> Result<Recording> {
    let mut files: Vec<String> = Vec::new();
    for path in paths {
        let rotated = format!("{path}.1");
        if std::path::Path::new(&rotated).exists() {
            files.push(rotated);
        }
        files.push(path.to_string());
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|f| seen.insert(f.clone()));

    let mut recording = Recording::default();
    for path in &files {
        let file = std::fs::File::open(path).with_context(|| format!("cannot open {path}"))?;
        recording
            .read(std::io::BufReader::new(file))
            .with_context(|| format!("cannot read {path}"))?;
    }
    Ok(recording)
}

pub fn run(args: &[String]) -> Result<()> {
    let mut paths: Vec<&str> = Vec::new();
    let (mut peer, mut json, mut all, mut history) = (None, false, false, false);
    let (mut port, mut process, mut since, mut idle) = (None, None, None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().with_context(|| format!("{arg} requires a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "--json" => json = true,
            "--all" => all = true,
            "--history" => history = true,
            "--peer" => peer = Some(value()?.as_str()),
            "--port" => port = Some(value()?.parse::<u16>().context("invalid port")?),
            "--process" => process = Some(value()?.as_str()),
            "--since" => since = Some(parse_duration(value()?)?),
            "--idle-timeout" => idle = Some(parse_duration(value()?)?),
            a if a.starts_with('-') => bail!("unknown option: {a}"),
            a => paths.push(a),
        }
    }
    if paths.is_empty() {
        paths.push(DEFAULT_RECORDING);
    }
    let recording = load(&paths)?;
    let peer = peer.map(|p| load(&[p])).transpose()?;
    let cutoff = since.map_or(0, |s| {
        let now = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0) as u64;
        now.saturating_sub(s.saturating_mul(SEC))
    });
    if history {
        let mut found: Vec<&Connection> = recording
            .connections
            .iter()
            .filter(|c| {
                c.ended_ns.unwrap_or(u64::MAX) >= cutoff
                    && port.map_or(true, |p| c.local.port() == p || c.remote.port() == p)
                    && process.map_or(true, |p| c.process.as_deref() == Some(p))
            })
            .collect();
        found.sort_by_key(|c| c.ended_ns.unwrap_or(u64::MAX));
        let recent = &found[found.len().saturating_sub(50)..];
        println!("{}", serde_json::to_string_pretty(recent)?);
        return Ok(());
    }
    let mut verdicts = analyze(&recording, peer.as_ref(), idle);
    verdicts.retain(|v| {
        v.failed_at_ns >= cutoff
            && port.map_or(true, |p| v.local.port() == p || v.remote.port() == p)
            && process.map_or(true, |p| v.process.as_deref() == Some(p))
    });

    if json {
        println!("{}", serde_json::to_string_pretty(&verdicts)?);
        return Ok(());
    }
    if verdicts.is_empty() {
        println!(
            "No failed connections found ({} connection(s) recorded on '{}').",
            recording.connections.len(),
            recording.host
        );
        return Ok(());
    }
    if all {
        verdicts.iter().for_each(|v| print_verdict(v, 0));
        return Ok(());
    }
    // Show the most recent of each kind; one broken service can fail thousands of times.
    let service = |v: &Verdict| if v.inbound { v.local } else { v.remote };
    let key = |v: &Verdict| (v.cause, v.confidence, service(v), v.process.clone());
    let mut counts: HashMap<_, usize> = HashMap::new();
    for v in &verdicts {
        *counts.entry(key(v)).or_default() += 1;
    }
    let mut latest = Vec::new();
    for v in verdicts.iter().rev() {
        if let Some(n) = counts.remove(&key(v)) {
            latest.push((v, n - 1));
        }
    }
    latest.iter().rev().for_each(|(v, n)| print_verdict(v, *n));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::{Checkpoint, Event, Header, Line};
    use Cause::*;
    use Confidence::*;

    const T0: u64 = 1_000 * SEC;
    const SENT: Kind = Kind::DataSent { bytes: 100 };
    const RECV: Kind = Kind::DataReceived { bytes: 100 };
    const FIN: Kind = Kind::FinReceived;
    const RX: Kind = Kind::ResetReceived;
    const TX: Kind = Kind::ResetSent;
    const KILLED: Kind = Kind::ProcessExited { signal: Some(9) };
    const SYN: Kind = Kind::Retransmit { bytes: 0, count: 2, syn: true };
    const BIG: Kind = Kind::Retransmit { bytes: 1448, count: 4, syn: false };

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    /// Events are (second, kind); a silence is written as its (start, end).
    fn conn(id: &str, flip: bool, open: bool, events: &[(u64, Kind)]) -> Connection {
        let (a, b) = (addr("10.0.0.1:5000"), addr("10.0.0.2:443"));
        let last = events.last().map(|e| T0 + e.0 * SEC);
        let failed = events.last().is_some_and(|e| {
            matches!(e.1, Kind::ResetReceived | Kind::ResetSent | Kind::TimedOut | Kind::GaveUp)
        });
        Connection {
            id: id.into(),
            local: if flip { b } else { a },
            remote: if flip { a } else { b },
            inbound: flip,
            process: Some("api".into()),
            pid: Some(1),
            netns: 0,
            created_ns: T0,
            established_ns: open.then_some(T0),
            ended_ns: last.filter(|_| failed),
            local_seq: open.then_some(if flip { 222 } else { 111 }),
            remote_seq: open.then_some(if flip { 111 } else { 222 }),
            events: events
                .iter()
                .map(|(s, k)| Event { ts_ns: T0 + s * SEC, until_ns: None, kind: k.clone() })
                .collect(),
        }
    }

    fn silent(mut c: Connection, from: u64, to: u64) -> Connection {
        let e = Event { ts_ns: T0 + from * SEC, until_ns: Some(T0 + to * SEC), kind: Kind::Silence };
        let at = c.events.iter().position(|x| x.ts_ns >= T0 + to * SEC).unwrap_or(c.events.len());
        c.events.insert(at, e);
        c
    }

    fn rec(host: &str, lost: u64, conns: Vec<Connection>, packets: Vec<Packet>) -> Recording {
        let mut r = Recording::default();
        r.push(Line::Header(Header {
            format: 1,
            host: host.into(),
            started_ns: T0 - SEC,
            sees_firewall_drops: true,
        }))
        .unwrap();
        conns.into_iter().for_each(|c| r.push(Line::Connection(c)).unwrap());
        packets.into_iter().for_each(|p| r.push(Line::Packet(p)).unwrap());
        r.push(Line::Checkpoint(Checkpoint { ts_ns: T0 + 10_000 * SEC, lost })).unwrap();
        r
    }
    fn a(open: bool, events: &[(u64, Kind)]) -> Recording {
        rec("a", 0, vec![conn("a1", false, open, events)], vec![])
    }
    fn b(events: &[(u64, Kind)]) -> Recording {
        rec("b", 0, vec![conn("b1", true, true, events)], vec![])
    }
    fn packet(kind: PacketKind, sec: u64, syn: bool) -> Packet {
        Packet {
            ts_ns: T0 + sec * SEC,
            src: addr("10.0.0.1:5000"),
            dst: addr("10.0.0.2:443"),
            seq: 110,
            syn,
            netns: 0,
            kind,
        }
    }
    fn check(r: &Recording, p: Option<&Recording>, cause: Cause, confidence: Confidence) {
        let v = analyze(r, p, None);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].cause, v[0].confidence), (cause, confidence), "{:?}", v[0]);
    }

    #[test]
    fn idle_timeout_needs_an_unanswered_silence_and_an_innocent_peer() {
        let c = silent(conn("a1", false, true, &[(1, SENT), (353, SENT), (353, RX)]), 1, 353);
        let local = rec("a", 0, vec![c.clone()], vec![]);
        check(&local, None, IdleTimeoutOnPath, Likely);
        check(&local, Some(&b(&[(1, RECV)])), IdleTimeoutOnPath, Likely);
        check(&local, Some(&b(&[(353, TX)])), RemoteReset, Proven);
        // A silence the connection recovered from is not the cause.
        let recovered =
            silent(conn("a1", false, true, &[(400, SENT), (401, RECV), (402, RX)]), 1, 400);
        check(&rec("a", 0, vec![recovered], vec![]), None, Unknown, Unproven);
        // Some devices drop silently instead of resetting.
        let dropped = silent(
            conn("a1", false, true, &[(353, SENT), (354, BIG), (900, Kind::TimedOut)]),
            1,
            353,
        );
        check(&rec("a", 0, vec![dropped], vec![]), None, IdleTimeoutOnPath, Likely);
    }

    #[test]
    fn a_known_idle_timeout_replaces_the_cloud_defaults() {
        let c = silent(conn("a1", false, true, &[(61, SENT), (61, RX)]), 0, 61);
        let r = rec("a", 0, vec![c], vec![]);
        check(&r, None, Unknown, Unproven);
        assert_eq!(analyze(&r, None, Some(60))[0].cause, IdleTimeoutOnPath);
        assert_eq!(analyze(&r, None, Some(90))[0].cause, Unknown);
    }

    #[test]
    fn a_reset_is_only_blamed_on_the_path_with_a_complete_peer() {
        let local = a(true, &[(1, SENT), (2, RX)]);
        check(&local, None, Unknown, Unproven);
        check(&local, Some(&b(&[(1, RECV)])), ResetOnPath, Proven);

        let conns = || vec![conn("b1", true, true, &[(1, RECV)])];
        check(&local, Some(&rec("b", 3, conns(), vec![])), Unknown, Unproven);

        let mut blind = rec("b", 0, conns(), vec![]);
        blind.sees_firewall_drops = false;
        check(&local, Some(&blind), Unknown, Unproven);

        let mut late = conns();
        late[0].established_ns = None;
        check(&local, Some(&rec("b", 0, late, vec![])), Unknown, Unproven);

        // The other server closed first, so the reset may have come from it.
        let mut gone = conns();
        gone[0].ended_ns = Some(T0 + SEC);
        check(&local, Some(&rec("b", 0, gone, vec![])), Unknown, Unproven);

        // Recording stopped before the failure.
        let mut short = Recording::default();
        let h = Header { format: 1, host: "b".into(), started_ns: T0, sees_firewall_drops: true };
        short.push(Line::Header(h)).unwrap();
        short.push(Line::Connection(conns().remove(0))).unwrap();
        short.push(Line::Checkpoint(Checkpoint { ts_ns: T0 + SEC, lost: 0 })).unwrap();
        check(&local, Some(&short), Unknown, Unproven);
    }

    #[test]
    fn both_ends_match_through_address_translation() {
        let local = a(true, &[(1, SENT), (2, RX)]);
        let mut c = conn("b1", true, true, &[(2, TX)]);
        c.remote = addr("203.0.113.9:61000");
        check(&local, Some(&rec("b", 0, vec![c.clone()], vec![])), RemoteReset, Proven);
        // Same addresses but different sequence numbers: a reused port, not this one.
        let mut reused = conn("b1", true, true, &[(2, TX)]);
        reused.local_seq = Some(9);
        check(&local, Some(&rec("b", 0, vec![reused], vec![])), Unknown, Unproven);
        // Two candidates prove nothing.
        let mut twin = c.clone();
        twin.id = "b2".into();
        check(&local, Some(&rec("b", 0, vec![c, twin], vec![])), Unknown, Unproven);
    }

    #[test]
    fn one_recording_holding_both_ends_gives_one_verdict() {
        let both = vec![
            conn("a1", false, true, &[(1, SENT), (2, RX)]),
            conn("b1", true, true, &[(2, KILLED), (2, TX)]),
        ];
        check(&rec("a", 0, both, vec![]), None, RemoteProcessExited, Proven);
    }

    #[test]
    fn process_exit_is_reported_on_the_right_host() {
        check(&a(true, &[(1, KILLED), (1, TX)]), None, LocalProcessExited, Proven);
        check(&a(true, &[(1, TX)]), None, LocalReset, Proven);
        let peer = b(&[(1, KILLED), (1, TX)]);
        check(&a(true, &[(1, SENT), (2, RX)]), Some(&peer), RemoteProcessExited, Proven);
    }

    #[test]
    fn using_a_closed_connection() {
        check(&a(true, &[(5, FIN), (6, SENT), (6, RX)]), None, ClosedConnectionReused, Proven);
        check(&a(true, &[(5, SENT), (5, FIN), (5, RX)]), None, ClosedConnectionReused, Likely);
        check(&a(true, &[(5, FIN), (6, RX)]), None, Unknown, Unproven);
        // The harmless direction: we reset after the other side finished.
        assert!(analyze(&a(true, &[(5, FIN), (6, TX)]), None, None).is_empty());
        // A reset after we closed matters only if we were still waiting for an answer.
        let close = |sending_only| (5, Kind::LocalClose { sending_only });
        assert!(analyze(&a(true, &[close(false), (6, RX)]), None, None).is_empty());
        check(&a(true, &[close(true), (6, RX)]), None, Unknown, Unproven);
    }

    #[test]
    fn refused_connections() {
        let local = a(false, &[(0, RX)]);
        check(&local, None, ConnectionRefused, Likely);
        let peer = rec("b", 0, vec![], vec![packet(PacketKind::ResetNoSocket, 0, true)]);
        check(&local, Some(&peer), ConnectionRefused, Proven);
        // A firewall that rejects with a reset is a firewall, not a missing service.
        let peer = rec("b", 0, vec![], vec![packet(PacketKind::FirewallDrop, 0, true)]);
        check(&local, Some(&peer), RemoteFirewall, Proven);
    }

    #[test]
    fn attempts_that_nobody_answered() {
        let local = a(false, &[(1, SYN), (7, Kind::TimedOut)]);
        check(&local, None, Unknown, Unproven);
        let peer = |k, sec| rec("b", 0, vec![], vec![packet(k, sec, true)]);
        check(&local, Some(&peer(PacketKind::FirewallDrop, 1)), RemoteFirewall, Proven);
        check(&local, Some(&peer(PacketKind::AcceptQueueFull, 1)), AcceptQueueFull, Proven);
        // A drop from long after this attempt is not evidence about it.
        check(&local, Some(&peer(PacketKind::FirewallDrop, 60)), Unknown, Unproven);
        check(&a(false, &[(1, SYN), (3, Kind::GaveUp)]), None, Unknown, Unproven);
        // A lost IPv4/IPv6 race is normal.
        assert!(analyze(&a(false, &[(0, Kind::GaveUp)]), None, None).is_empty());
    }

    #[test]
    fn a_syn_is_matched_through_address_translation() {
        let mut c = conn("a1", false, false, &[(1, SYN), (7, Kind::TimedOut)]);
        c.local_seq = Some(111);
        let mut p = packet(PacketKind::FirewallDrop, 1, true);
        p.src = addr("203.0.113.9:61000");
        let peer = rec("b", 0, vec![], vec![p]);
        check(&rec("a", 0, vec![c], vec![]), Some(&peer), RemoteFirewall, Proven);
    }

    #[test]
    fn size_blackhole_requires_small_data_to_have_worked() {
        let tail = [(3, BIG), (60, Kind::TimedOut)];
        let worked = [&[(1, SENT), (2, RECV)][..], &tail].concat();
        check(&a(true, &worked), None, PacketTooLargeForPath, Likely);
        check(&a(true, &tail), None, Unknown, Unproven);
        let small = |count| (3, Kind::Retransmit { bytes: 300, count, syn: false });
        let probed = [&[(1, SENT), (2, RECV), small(1)][..], &tail].concat();
        check(&a(true, &probed), None, PacketTooLargeForPath, Likely);
        let everything = [&[(1, SENT), (2, RECV), small(6)][..], &tail].concat();
        check(&a(true, &everything), None, Unknown, Unproven);
    }

    #[test]
    fn keepalive_failure_is_a_timeout_not_a_local_reset() {
        check(&a(true, &[(1, RECV), (60, TX), (60, Kind::TimedOut)]), None, Unknown, Unproven);
    }

    #[test]
    fn lost_events_downgrade_inferences_but_not_direct_observations() {
        let idle = silent(conn("a1", false, true, &[(353, SENT), (353, RX)]), 0, 353);
        check(&rec("a", 1, vec![idle], vec![]), None, IdleTimeoutOnPath, Unproven);
        let direct = conn("a1", false, true, &[(1, TX)]);
        check(&rec("a", 1, vec![direct], vec![]), None, LocalReset, Proven);
    }

    #[test]
    fn healthy_connections_are_silent() {
        assert!(analyze(&a(true, &[(1, SENT), (2, FIN)]), None, None).is_empty());
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("90").unwrap(), 90);
        assert_eq!(parse_duration("2h").unwrap(), 7200);
        assert!(parse_duration("2 weeks").is_err());
        assert!(parse_duration("m").is_err());
        assert!(parse_duration("99999999999999999999d").is_err());
    }

    #[test]
    fn bad_input_names_the_line_and_a_partial_last_line_is_ignored() {
        let header = r#"{"type":"header","format":1,"host":"a","started_ns":1,"sees_firewall_drops":true}"#;
        let read = |s: String| Recording::default().read(s.as_bytes());
        assert!(read(format!("{header}\nnope\n")).unwrap_err().to_string().contains("line 2"));
        assert!(read(format!("{header}\n{{\"type\":\"conn")).is_ok());
        assert!(read(String::new()).is_err());
        assert!(read(header.replace("\"format\":1", "\"format\":9") + "\n").is_err());
    }

    #[test]
    fn shipped_example_matches_its_documentation() {
        let read = |s: &str| {
            let mut r = Recording::default();
            r.read(s.as_bytes()).unwrap();
            r
        };
        let client = read(include_str!("../../examples/why/client.jsonl"));
        let server = read(include_str!("../../examples/why/server.jsonl"));
        check(&client, Some(&server), IdleTimeoutOnPath, Likely);
    }

    #[test]
    fn the_rotated_half_of_a_recording_is_read_once() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("r.jsonl").to_str().unwrap().to_string();
        let rotated = format!("{path}.1");
        let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/why/client.jsonl");
        std::fs::copy(example, &rotated).unwrap();
        // Just rotated: the new file has a header and nothing else yet.
        let text = std::fs::read_to_string(example).unwrap();
        std::fs::write(&path, format!("{}\n", text.lines().next().unwrap())).unwrap();

        let expected = load(&[example]).unwrap().connections.len();
        assert!(expected > 0);
        assert_eq!(load(&[&path]).unwrap().connections.len(), expected);
        assert_eq!(load(&[&rotated, &path]).unwrap().connections.len(), expected);
    }
}
