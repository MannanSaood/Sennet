//! The connection recording format: JSON Lines, no payloads.
//!
//! A file is a sequence of runs. Each run starts with a header; checkpoints
//! state how far the recording is known to be complete and how much was lost.

use std::collections::HashMap;
use std::io::BufRead;
use std::net::SocketAddr;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Line {
    Header(Header),
    Connection(Connection),
    Packet(Packet),
    Checkpoint(Checkpoint),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Header {
    pub format: u32,
    pub host: String,
    pub started_ns: u64,
    /// Whether this kernel can report packets dropped by the firewall.
    pub sees_firewall_drops: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Checkpoint {
    pub ts_ns: u64,
    /// Observations discarded since the run started.
    pub lost: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub inbound: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default)]
    pub netns: u32,
    pub created_ns: u64,
    /// Absent when the connection never opened, or opened before recording began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub established_ns: Option<u64>,
    /// Absent when the connection was still open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_ns: Option<u64>,
    /// First sequence number of each direction. NAT normally preserves these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_seq: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_seq: Option<u32>,
    pub events: Vec<Event>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub ts_ns: u64,
    /// End of a run of identical observations, or of a silence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_ns: Option<u64>,
    #[serde(flatten)]
    pub kind: Kind,
}

impl Event {
    pub fn end(&self) -> u64 {
        self.until_ns.unwrap_or(self.ts_ns)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    DataSent {
        bytes: u32,
    },
    DataReceived {
        bytes: u32,
    },
    Retransmit {
        /// Smallest segment in the run.
        bytes: u32,
        count: u16,
        #[serde(default)]
        syn: bool,
    },
    /// Nothing was sent or received, not even an acknowledgement.
    Silence,
    FinReceived,
    LocalClose {
        /// The application can still receive (a half-close).
        #[serde(default)]
        sending_only: bool,
    },
    /// The connection was closed by the kernel because its process was exiting.
    ProcessExited {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signal: Option<u8>,
    },
    ResetSent,
    ResetReceived,
    TimedOut,
    Unreachable,
    /// The application closed the socket before the connection opened.
    GaveUp,
    IcmpRefused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Packet {
    pub ts_ns: u64,
    pub src: SocketAddr,
    pub dst: SocketAddr,
    pub seq: u32,
    pub syn: bool,
    #[serde(default)]
    pub netns: u32,
    pub kind: PacketKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PacketKind {
    FirewallDrop,
    AcceptQueueFull,
    /// This host answered the packet with a reset because no socket owned it.
    ResetNoSocket,
}

#[derive(Debug, Default)]
pub struct Recording {
    pub host: String,
    pub sees_firewall_drops: bool,
    pub connections: Vec<Connection>,
    pub packets: Vec<Packet>,
    checkpoints: Vec<Checkpoint>,
    lost_base: u64,
    by_id: HashMap<String, usize>,
}

impl Recording {
    pub fn push(&mut self, line: Line) -> Result<()> {
        match line {
            Line::Header(h) => {
                if h.format != FORMAT {
                    bail!("unsupported recording format {}", h.format);
                }
                if self.checkpoints.is_empty() {
                    self.sees_firewall_drops = true;
                } else if self.host != h.host {
                    bail!("mixes recordings from '{}' and '{}'", self.host, h.host);
                }
                self.host = h.host;
                self.sees_firewall_drops &= h.sees_firewall_drops;
                self.lost_base = self.checkpoints.last().map_or(0, |c| c.lost);
                self.checkpoints.push(Checkpoint { ts_ns: h.started_ns, lost: self.lost_base });
            }
            _ if self.checkpoints.is_empty() => bail!("expected a header first"),
            // A snapshot of an open connection is replaced by its final record.
            Line::Connection(c) => match self.by_id.get(&c.id) {
                Some(&i) => self.connections[i] = c,
                None => {
                    self.by_id.insert(c.id.clone(), self.connections.len());
                    self.connections.push(c);
                }
            },
            Line::Packet(p) => self.packets.push(p),
            Line::Checkpoint(c) => self
                .checkpoints
                .push(Checkpoint { ts_ns: c.ts_ns, lost: self.lost_base + c.lost }),
        }
        Ok(())
    }

    pub fn read(&mut self, mut reader: impl BufRead) -> Result<()> {
        let mut text = String::new();
        for number in 1.. {
            text.clear();
            if reader.read_line(&mut text)? == 0 {
                break;
            }
            if text.trim().is_empty() {
                continue;
            }
            match serde_json::from_str(&text) {
                Ok(line) => self.push(line).with_context(|| format!("line {number}"))?,
                // The recorder may be part-way through writing the last line.
                Err(_) if !text.ends_with('\n') => break,
                Err(e) => return Err(e).with_context(|| format!("line {number}: not a recording")),
            }
        }
        if self.checkpoints.is_empty() {
            bail!("recording is empty");
        }
        Ok(())
    }

    /// The last moment this recording is known to cover.
    pub fn covers_until(&self) -> u64 {
        self.checkpoints.last().map_or(0, |c| c.ts_ns)
    }

    /// Observations lost at any point that could overlap `from..=to`.
    pub fn lost_during(&self, from: u64, to: u64) -> u64 {
        let before = self.checkpoints.iter().rev().find(|c| c.ts_ns <= from);
        let after = self.checkpoints.iter().find(|c| c.ts_ns >= to).or(self.checkpoints.last());
        after.map_or(0, |c| c.lost).saturating_sub(before.map_or(0, |c| c.lost))
    }

    /// Forget history older than `before`, for long-running in-memory use.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn prune(&mut self, before: u64) {
        self.connections.retain(|c| c.ended_ns.unwrap_or(u64::MAX) >= before);
        self.packets.retain(|p| p.ts_ns >= before);
        self.by_id = self
            .connections
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id.clone(), i))
            .collect();
        let keep = self.checkpoints.iter().rposition(|c| c.ts_ns <= before).unwrap_or(0);
        self.checkpoints.drain(..keep);
    }
}
