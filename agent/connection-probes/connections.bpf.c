// SPDX-License-Identifier: (GPL-2.0-only OR BSD-2-Clause)
//
// Connection flight recorder. Each TCP connection keeps a short ring of recent
// observations in kernel memory. The ring leaves the kernel once, when the
// connection ends. No payload is ever read.
//
// Kernel types are declared with only the fields used here. CO-RE relocates
// them against the running kernel's BTF, so no offsets are guessed.

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;
typedef int s32;
typedef long long s64;
typedef u8 __u8;
typedef u16 __u16;
typedef u32 __u32;
typedef u64 __u64;
typedef s32 __s32;
typedef s64 __s64;
typedef short __s16;
typedef u16 __be16;
typedef u32 __be32;
typedef u64 __be64;
typedef u32 __wsum;
typedef _Bool bool;

enum { BPF_ANY = 0, BPF_NOEXIST = 1 };
enum { BPF_F_NO_PREALLOC = 1 };
enum {
	BPF_MAP_TYPE_HASH = 1,
	BPF_MAP_TYPE_PERCPU_ARRAY = 6,
	BPF_MAP_TYPE_LRU_HASH = 9,
	BPF_MAP_TYPE_RINGBUF = 27,
};

#include <bpf/bpf_helpers.h>
#include <bpf/bpf_core_read.h>
#include <bpf/bpf_endian.h>

#define CORE __attribute__((preserve_access_index))

struct in6_addr { union { u8 u6_addr8[16]; } in6_u; } CORE;
struct ns_common { unsigned int inum; } CORE;
struct net { struct ns_common ns; } CORE;
typedef struct { struct net *net; } CORE possible_net_t;

struct sock_common {
	__be32 skc_daddr;
	__be32 skc_rcv_saddr;
	__be16 skc_dport;
	unsigned short skc_family;
	volatile unsigned char skc_state;
	possible_net_t skc_net;
	struct in6_addr skc_v6_daddr;
	struct in6_addr skc_v6_rcv_saddr;
} CORE;
struct sock {
	struct sock_common __sk_common;
	int sk_err;
	u32 sk_ack_backlog;
	u32 sk_max_ack_backlog;
	u16 sk_protocol;
	u8 sk_shutdown;
} CORE;
struct inet_sock { __be16 inet_sport; } CORE;
struct tcp_sock { u32 rcv_nxt; u32 snd_una; } CORE;
struct net_device { possible_net_t nd_net; } CORE;
struct sk_buff {
	struct net_device *dev;
	struct sock *sk;
	unsigned int len;
	u16 transport_header;
	u16 network_header;
	unsigned char *head;
} CORE;
struct task_struct { unsigned int flags; int exit_code; } CORE;

struct iphdr_raw { u8 vihl, tos; u16 len, id, frag; u8 ttl, proto; u16 sum; u32 saddr, daddr; };
struct ip6hdr_raw { u32 vtc; u16 plen; u8 nexthdr, hops; u8 saddr[16], daddr[16]; };
struct tcphdr_raw { u16 sport, dport; u32 seq, ack; u8 doff, flags; };
#define TCP_RST 0x04

#if defined(__TARGET_ARCH_x86)
struct pt_regs {
	unsigned long r15, r14, r13, r12, bp, bx, r11, r10, r9, r8, ax, cx, dx, si, di;
};
#define ARG1(r) ((r)->di)
#define ARG3(r) ((r)->dx)
#define ARG4(r) ((r)->cx)
#elif defined(__TARGET_ARCH_arm64)
struct pt_regs { u64 regs[31]; };
#define ARG1(r) ((r)->regs[0])
#define ARG3(r) ((r)->regs[2])
#define ARG4(r) ((r)->regs[3])
#else
#error "unsupported architecture"
#endif

#define AF_INET 2
#define AF_INET6 10
#define PF_EXITING 0x4
#define SEC_NS 1000000000ULL
#define SLOTS 16

enum { ST_ESTABLISHED = 1, ST_SYN_SENT, ST_SYN_RECV, ST_FIN_WAIT1, ST_FIN_WAIT2,
       ST_TIME_WAIT, ST_CLOSE, ST_CLOSE_WAIT, ST_LAST_ACK, ST_LISTEN };

// Keep in sync with agent/src/record.rs.
enum kind {
	K_DATA_SENT = 1, K_DATA_RECEIVED, K_RETRANSMIT, K_SILENCE, K_FIN_RECEIVED,
	K_LOCAL_CLOSE, K_PROCESS_EXIT, K_RESET_SENT, K_RESET_RECEIVED, K_TIMED_OUT,
	K_UNREACHABLE, K_GAVE_UP, K_ICMP_REFUSED,
};
enum packet_kind { P_FIREWALL_DROP = 1, P_ACCEPT_QUEUE_FULL, P_RESET_NO_SOCKET };

struct event {
	u64 first_ns, last_ns;
	u32 bytes;
	u16 count;
	u8 kind;
	u8 detail; // K_PROCESS_EXIT: signal; K_RETRANSMIT: bit 0 SYN, bit 1 large;
	           // K_LOCAL_CLOSE: 1 if only sending was shut down
};

struct conn {
	u64 created_ns, established_ns, ended_ns, activity_ns;
	u32 local_seq, remote_seq; // first byte each side sends; survives NAT
	u8 laddr[16], raddr[16];
	u16 lport, rport, family;
	u8 inbound, final;
	u32 pid, netns;
	u8 comm[16];
	u32 total, _pad;
	struct event events[SLOTS];
};

struct flow { u8 saddr[16], daddr[16]; u16 sport, dport, family; u8 kind, syn; };
struct packet { u64 ts_ns; struct flow flow; u32 seq, netns; };

struct {
	__uint(type, BPF_MAP_TYPE_HASH);
	__uint(map_flags, BPF_F_NO_PREALLOC);
	__uint(max_entries, 65536);
	__type(key, u64);
	__type(value, struct conn);
} CONNS SEC(".maps");

struct {
	__uint(type, BPF_MAP_TYPE_PERCPU_ARRAY);
	__uint(max_entries, 1);
	__type(key, u32);
	__type(value, struct conn);
} BLANK SEC(".maps");

struct {
	__uint(type, BPF_MAP_TYPE_LRU_HASH);
	__uint(max_entries, 16384);
	__type(key, struct flow);
	__type(value, u64);
} RECENT SEC(".maps");

struct {
	__uint(type, BPF_MAP_TYPE_RINGBUF);
	__uint(max_entries, 8 * 1024 * 1024);
} OUTPUT SEC(".maps");

struct {
	__uint(type, BPF_MAP_TYPE_PERCPU_ARRAY);
	__uint(max_entries, 1);
	__type(key, u32);
	__type(value, u64);
} LOST SEC(".maps");

// Numbering differs between kernels; userspace fills this in before loading.
volatile const u32 NETFILTER_DROP_REASON = 0;
volatile const u32 NO_SOCKET_DROP_REASON = 0;

static __always_inline void lost(void)
{
	u32 zero = 0;
	u64 *n = bpf_map_lookup_elem(&LOST, &zero);
	if (n)
		*n += 1;
}

static __always_inline bool is_tcp(const struct sock *sk)
{
	u16 family = BPF_CORE_READ(sk, __sk_common.skc_family);
	return (family == AF_INET || family == AF_INET6) && BPF_CORE_READ(sk, sk_protocol) == 6;
}

static __always_inline struct conn *create(const struct sock *sk, u8 inbound, u64 now)
{
	u32 zero = 0;
	u64 key = (u64)sk;
	struct conn *blank = bpf_map_lookup_elem(&BLANK, &zero);

	if (!blank)
		return 0;
	if (bpf_map_update_elem(&CONNS, &key, blank, BPF_ANY)) {
		lost();
		return 0;
	}
	struct conn *c = bpf_map_lookup_elem(&CONNS, &key);
	if (c) {
		c->created_ns = now;
		c->inbound = inbound;
		c->netns = BPF_CORE_READ(sk, __sk_common.skc_net.net, ns.inum);
	}
	return c;
}

static __always_inline struct conn *find(const struct sock *sk)
{
	u64 key = (u64)sk;
	return bpf_map_lookup_elem(&CONNS, &key);
}

static __always_inline void set_owner(struct conn *c)
{
	c->pid = bpf_get_current_pid_tgid() >> 32;
	bpf_get_current_comm(c->comm, sizeof(c->comm));
}

static __always_inline void set_addresses(struct conn *c, const struct sock *sk)
{
	u16 sport = BPF_CORE_READ((const struct inet_sock *)sk, inet_sport);

	if (!sport)
		return;
	c->family = BPF_CORE_READ(sk, __sk_common.skc_family);
	c->lport = bpf_ntohs(sport);
	c->rport = bpf_ntohs(BPF_CORE_READ(sk, __sk_common.skc_dport));
	if (c->family == AF_INET) {
		BPF_CORE_READ_INTO((u32 *)c->laddr, sk, __sk_common.skc_rcv_saddr);
		BPF_CORE_READ_INTO((u32 *)c->raddr, sk, __sk_common.skc_daddr);
	} else {
		BPF_CORE_READ_INTO(&c->laddr, sk, __sk_common.skc_v6_rcv_saddr.in6_u.u6_addr8);
		BPF_CORE_READ_INTO(&c->raddr, sk, __sk_common.skc_v6_daddr.in6_u.u6_addr8);
	}
}

// Socket callbacks are serialised by the socket lock, except tcp_sendmsg entry.
// The worst case of that race is one overwritten slot, never a bad access.
static __always_inline void add(struct conn *c, u8 kind, u32 bytes, u8 detail, u64 first, u64 now)
{
	u32 total = c->total;
	struct event *last = &c->events[(total - 1) & (SLOTS - 1)];

	if (total && last->kind == kind && last->detail == detail && first - last->last_ns < SEC_NS &&
	    kind <= K_RETRANSMIT && last->count < 0xffff) {
		last->last_ns = now;
		last->count++;
		if (kind != K_RETRANSMIT)
			last->bytes += bytes;
		else if (bytes < last->bytes)
			last->bytes = bytes;
		return;
	}
	struct event *e = &c->events[total & (SLOTS - 1)];
	e->first_ns = first;
	e->last_ns = now;
	e->bytes = bytes;
	e->count = 1;
	e->kind = kind;
	e->detail = detail;
	c->total = total + 1;
}

static __always_inline void activity(struct conn *c, u64 now)
{
	u64 before = c->activity_ns;

	if (before && now > before && now - before >= 2 * SEC_NS)
		add(c, K_SILENCE, 0, 0, before, now);
	c->activity_ns = now;
}

static __always_inline void emit(const struct sock *sk, struct conn *c)
{
	u64 key = (u64)sk;

	if (bpf_ringbuf_output(&OUTPUT, c, sizeof(*c), 0))
		lost();
	bpf_map_delete_elem(&CONNS, &key);
}

static __always_inline bool exiting(u8 *signal)
{
	struct task_struct *task = (struct task_struct *)bpf_get_current_task();

	if (!(BPF_CORE_READ(task, flags) & PF_EXITING))
		return 0;
	*signal = BPF_CORE_READ(task, exit_code) & 0x7f;
	return 1;
}

static __always_inline void read_syn_seq(struct conn *c, const struct sock *sk)
{
	c->local_seq = BPF_CORE_READ((const struct tcp_sock *)sk, snd_una) + 1;
}

SEC("raw_tp/inet_sock_set_state")
int on_state(u64 *ctx)
{
	const struct sock *sk = (const struct sock *)ctx[0];
	int old = ctx[1], new = ctx[2];
	u64 now = bpf_ktime_get_ns();
	struct conn *c;

	if (new == ST_LISTEN || old == ST_LISTEN && new == ST_CLOSE || !is_tcp(sk))
		return 0;
	c = find(sk);
	if (new == ST_SYN_SENT || new == ST_SYN_RECV) {
		if (c) // the same socket is being reused after a disconnect
			emit(sk, c);
		c = create(sk, new == ST_SYN_RECV, now);
		if (c && new == ST_SYN_SENT)
			set_owner(c);
		return 0;
	}
	if (!c) {
		c = create(sk, old == ST_SYN_RECV, now);
		if (!c)
			return 0;
	}
	set_addresses(c, sk);

	if (new == ST_ESTABLISHED && (old == ST_SYN_SENT || old == ST_SYN_RECV)) {
		c->established_ns = now;
		c->activity_ns = now;
		c->local_seq = BPF_CORE_READ((const struct tcp_sock *)sk, snd_una);
		c->remote_seq = BPF_CORE_READ((const struct tcp_sock *)sk, rcv_nxt);
	} else if (new == ST_CLOSE_WAIT) {
		add(c, K_FIN_RECEIVED, 0, 0, now, now);
	} else if (new == ST_FIN_WAIT1 || new == ST_LAST_ACK) {
		u8 signal = 0;
		if (exiting(&signal))
			add(c, K_PROCESS_EXIT, 0, signal, now, now);
		else
			add(c, K_LOCAL_CLOSE, 0, BPF_CORE_READ(sk, sk_shutdown) != 3, now, now);
	} else if (new == ST_CLOSE) {
		int err = BPF_CORE_READ(sk, sk_err);
		u8 kind = 0;

		c->ended_ns = now;
		c->final = 1;
		if (old == ST_SYN_SENT)
			read_syn_seq(c, sk);
		if (err == 110)
			kind = K_TIMED_OUT;
		else if (err == 113 || err == 101)
			kind = K_UNREACHABLE;
		else if (err == 111)
			kind = K_ICMP_REFUSED; // ignored by userspace when a reset was seen
		else if (!err && old == ST_SYN_SENT)
			kind = K_GAVE_UP;
		if (kind)
			add(c, kind, 0, 0, now, now);
		// A local close sends its reset after this transition, so wait for the
		// socket to be destroyed. Anything else is finished now.
		if (err)
			emit(sk, c);
	}
	return 0;
}

SEC("raw_tp/tcp_destroy_sock")
int on_destroy(u64 *ctx)
{
	const struct sock *sk = (const struct sock *)ctx[0];
	struct conn *c = find(sk);

	if (c) {
		if (!c->ended_ns)
			c->ended_ns = bpf_ktime_get_ns();
		c->final = 1;
		emit(sk, c);
	}
	return 0;
}

SEC("kprobe/tcp_sendmsg")
int on_send(struct pt_regs *ctx)
{
	const struct sock *sk = (const struct sock *)ARG1(ctx);
	u64 now = bpf_ktime_get_ns();
	struct conn *c = find(sk);

	if (!c) {
		if (!is_tcp(sk) || BPF_CORE_READ(sk, __sk_common.skc_state) != ST_ESTABLISHED)
			return 0;
		c = create(sk, 0, now);
		if (!c)
			return 0;
		set_addresses(c, sk);
	}
	if (!c->pid)
		set_owner(c);
	activity(c, now);
	add(c, K_DATA_SENT, ARG3(ctx), 0, now, now);
	return 0;
}

static __always_inline bool parse(const struct sk_buff *skb, struct flow *f, u32 *seq,
				  struct tcphdr_raw *tcp)
{
	unsigned char *head = BPF_CORE_READ(skb, head);
	u16 net = BPF_CORE_READ(skb, network_header);
	unsigned char *ip = head + net;
	u8 version = 0;
	u32 hlen;

	if (net == 0xffff || bpf_probe_read_kernel(&version, 1, ip))
		return 0;
	if (version >> 4 == 4) {
		struct iphdr_raw h = {};
		bpf_probe_read_kernel(&h, sizeof(h), ip);
		if (h.proto != 6 || (h.frag & bpf_htons(0x1fff)))
			return 0;
		f->family = AF_INET;
		__builtin_memcpy(f->saddr, &h.saddr, 4);
		__builtin_memcpy(f->daddr, &h.daddr, 4);
		hlen = (h.vihl & 15) * 4;
	} else if (version >> 4 == 6) {
		struct ip6hdr_raw h = {};
		bpf_probe_read_kernel(&h, sizeof(h), ip);
		if (h.nexthdr != 6)
			return 0;
		f->family = AF_INET6;
		__builtin_memcpy(f->saddr, h.saddr, 16);
		__builtin_memcpy(f->daddr, h.daddr, 16);
		hlen = sizeof(h);
	} else {
		return 0;
	}
	if (bpf_probe_read_kernel(tcp, sizeof(*tcp), ip + hlen))
		return 0;
	f->sport = bpf_ntohs(tcp->sport);
	f->dport = bpf_ntohs(tcp->dport);
	f->syn = (tcp->flags & 0x12) == 0x02;
	*seq = bpf_ntohl(tcp->seq);
	return 1;
}

static __always_inline void emit_packet(const struct sk_buff *skb, const struct sock *sk, u8 kind)
{
	struct packet p = {};
	struct tcphdr_raw tcp = {};
	u64 now = bpf_ktime_get_ns(), *seen;

	if (!parse(skb, &p.flow, &p.seq, &tcp))
		return;
	if (kind == P_RESET_NO_SOCKET && tcp.flags & TCP_RST)
		return; // the kernel never answers a reset
	p.flow.kind = kind;
	seen = bpf_map_lookup_elem(&RECENT, &p.flow);
	if (seen && now - *seen < SEC_NS)
		return;
	bpf_map_update_elem(&RECENT, &p.flow, &now, BPF_ANY);
	p.ts_ns = now;
	if (sk)
		p.netns = BPF_CORE_READ(sk, __sk_common.skc_net.net, ns.inum);
	else
		p.netns = BPF_CORE_READ(skb, dev, nd_net.net, ns.inum);
	if (bpf_ringbuf_output(&OUTPUT, &p, sizeof(p), 0))
		lost();
}

SEC("raw_tp/tcp_probe")
int on_receive(u64 *ctx)
{
	const struct sock *sk = (const struct sock *)ctx[0];
	const struct sk_buff *skb = (const struct sk_buff *)ctx[1];
	u64 now = bpf_ktime_get_ns();
	struct conn *c = find(sk);
	struct tcphdr_raw tcp = {};
	u32 len, header;

	if (!c) {
		if (!is_tcp(sk))
			return 0;
		c = create(sk, 0, now);
		if (!c)
			return 0;
		set_addresses(c, sk);
	}
	activity(c, now); // acknowledgements and keepalives count as activity
	len = BPF_CORE_READ(skb, len);
	bpf_probe_read_kernel(&tcp, sizeof(tcp),
			      BPF_CORE_READ(skb, head) + BPF_CORE_READ(skb, transport_header));
	header = (tcp.doff >> 4) * 4;
	if (len > header)
		add(c, K_DATA_RECEIVED, len - header, 0, now, now);
	return 0;
}

SEC("raw_tp/tcp_retransmit_skb")
int on_retransmit(u64 *ctx)
{
	const struct sock *sk = (const struct sock *)ctx[0];
	const struct sk_buff *skb = (const struct sk_buff *)ctx[1];
	u64 now = bpf_ktime_get_ns();
	struct conn *c = find(sk);

	if (!c)
		return 0;
	bool syn = BPF_CORE_READ(sk, __sk_common.skc_state) == ST_SYN_SENT;
	if (syn) {
		set_addresses(c, sk);
		read_syn_seq(c, sk);
	}
	u32 len = BPF_CORE_READ(skb, len);
	add(c, K_RETRANSMIT, len, syn | (len >= 1200) << 1, now, now);
	return 0;
}

SEC("raw_tp/tcp_receive_reset")
int on_reset_received(u64 *ctx)
{
	const struct sock *sk = (const struct sock *)ctx[0];
	u64 now = bpf_ktime_get_ns();
	struct conn *c = find(sk);

	if (!c) {
		if (!is_tcp(sk))
			return 0;
		c = create(sk, 0, now);
		if (!c)
			return 0;
	}
	activity(c, now);
	add(c, K_RESET_RECEIVED, 0, 0, now, now);
	return 0;
}

SEC("raw_tp/tcp_send_reset")
int on_reset_sent(u64 *ctx)
{
	const struct sock *sk = (const struct sock *)ctx[0];
	const struct sk_buff *skb = (const struct sk_buff *)ctx[1];
	u64 now = bpf_ktime_get_ns();
	struct conn *c = sk ? find(sk) : 0;
	u8 state = sk ? BPF_CORE_READ(sk, __sk_common.skc_state) : ST_CLOSE;

	if (!c && (state == ST_CLOSE || state == ST_LISTEN || state == ST_TIME_WAIT)) {
		if (skb) // the packet being answered: no socket owns this connection
			emit_packet(skb, 0, P_RESET_NO_SOCKET);
		return 0;
	}
	if (!c) {
		c = create(sk, 0, now);
		if (!c)
			return 0;
		set_addresses(c, sk);
	}
	u8 signal = 0;
	// Already closed means this runs inside close(), so "current" is the owner.
	if (c->ended_ns && exiting(&signal))
		add(c, K_PROCESS_EXIT, 0, signal, now, now);
	add(c, K_RESET_SENT, 0, 0, now, now);
	return 0;
}

SEC("raw_tp/kfree_skb")
int on_drop(u64 *ctx)
{
	const struct sk_buff *skb = (const struct sk_buff *)ctx[0];

	u32 reason = ctx[2];

	if (NETFILTER_DROP_REASON && reason == NETFILTER_DROP_REASON)
		emit_packet(skb, BPF_CORE_READ(skb, sk), P_FIREWALL_DROP);
	// Older kernels, 6.8 among them, do not report resets sent without a socket.
	else if (NO_SOCKET_DROP_REASON && reason == NO_SOCKET_DROP_REASON)
		emit_packet(skb, 0, P_RESET_NO_SOCKET);
	return 0;
}

SEC("kprobe/tcp_conn_request")
int on_connection_request(struct pt_regs *ctx)
{
	const struct sock *sk = (const struct sock *)ARG3(ctx);
	const struct sk_buff *skb = (const struct sk_buff *)ARG4(ctx);

	// The kernel's own test for a full accept queue; it drops the SYN next.
	if (BPF_CORE_READ(sk, sk_ack_backlog) > BPF_CORE_READ(sk, sk_max_ack_backlog))
		emit_packet(skb, sk, P_ACCEPT_QUEUE_FULL);
	return 0;
}

char LICENSE[] SEC("license") = "Dual BSD/GPL";
