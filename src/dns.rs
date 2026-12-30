//! Hostname resolution: macOS `DNSServiceGetAddrInfo()` (DNS-SD) without `Network.framework` or
//! `Foundation`, and native `ToSocketAddrs` on Linux and FreeBSD.

use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::time::Duration;

/// The time limit for resolving a hostname, unless the caller sets another.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, msg.into())
}

/// Resolve `host:port` or `[ipv6]:port` for `ureq::AgentBuilder::resolver`.
pub fn resolve_netloc(netloc: &str) -> io::Result<Vec<SocketAddr>> {
    let (host, port_str) = match netloc.strip_prefix('[') {
        Some(rest) => rest
            .split_once("]:")
            .ok_or_else(|| invalid(format!("invalid bracketed address: {netloc}")))?,
        None => netloc
            .rsplit_once(':')
            .ok_or_else(|| invalid(format!("missing port in address: {netloc}")))?,
    };
    let port: u16 = port_str
        .parse()
        .map_err(|_| invalid(format!("invalid port in address: {netloc}")))?;
    resolve_host(host, port, DEFAULT_TIMEOUT)
}

/// Resolve `host` and `port` within `timeout`.
///
/// Numeric IP literals (including bracketed IPv6 and `%scope_id`) parse directly without DNS.
/// On macOS, hostnames resolve exclusively via Apple's public `DNSServiceGetAddrInfo()` API
/// (`libsystem_dnssd` inside `libSystem`), with no fallback to `getaddrinfo()`.
pub fn resolve_host(host: &str, port: u16, timeout: Duration) -> io::Result<Vec<SocketAddr>> {
    let host = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    if host.is_empty() {
        return Err(invalid("empty hostname"));
    }
    if let Some(addr) = parse_ip_literal(host, port)? {
        return Ok(vec![addr]);
    }
    #[cfg(target_os = "macos")]
    {
        macos::resolve(host, port, timeout)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = timeout;
        use std::net::ToSocketAddrs;
        let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs()?.collect();
        if addrs.is_empty() {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                format!("no addresses found for {host}"),
            ));
        }
        Ok(addrs)
    }
}

/// Parse an IP address, including an IPv6 scope that is an interface name. `None` if the text is
/// not an address.
fn parse_ip_literal(host: &str, port: u16) -> io::Result<Option<SocketAddr>> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Ok(Some(SocketAddr::new(IpAddr::V4(ip), port)));
    }
    let (addr_part, scope_part) = host
        .split_once('%')
        .map_or((host, None), |(a, s)| (a, Some(s)));
    let Ok(ip6) = addr_part.parse::<Ipv6Addr>() else {
        return Ok(None);
    };
    let scope_id = match scope_part {
        None => 0,
        Some(raw) => match raw.parse::<u32>() {
            Ok(num) => num,
            Err(_) => {
                let cname =
                    std::ffi::CString::new(raw).map_err(|_| invalid("NUL byte in IPv6 scope"))?;
                let idx = unsafe { libc::if_nametoindex(cname.as_ptr()) };
                if idx == 0 {
                    return Err(invalid(format!("unknown IPv6 interface scope {raw:?}")));
                }
                idx
            }
        },
    };
    Ok(Some(SocketAddr::V6(SocketAddrV6::new(
        ip6, port, 0, scope_id,
    ))))
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use crate::interrupt::{cancel_fd, is_cancelled};
    use std::cell::UnsafeCell;
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::time::Instant;

    type DNSServiceRef = *mut c_void;
    const K_FLAGS_MORE_COMING: u32 = 0x1;
    const K_FLAGS_ADD: u32 = 0x2;
    const K_FLAGS_RETURN_INTERMEDIATES: u32 = 0x1000;
    const K_FLAGS_TIMEOUT: u32 = 0x10000;
    const K_PROTO_BOTH: u32 = 0x1 | 0x2; // IPv4 | IPv6
    /// `<dns_sd.h>` reserves `0xfffffffb..=0xffffffff` for pseudo-interface sentinels; use
    /// `0xfffffff0` to keep headroom for any future downward-allocated sentinels.
    const K_IFACE_SENTINEL_MIN: u32 = 0xffff_fff0;
    const K_ERR_NO_SUCH_RECORD: i32 = -65554;
    const K_ERR_SERVICE_NOT_RUNNING: i32 = -65563;
    const K_ERR_TIMEOUT: i32 = -65568;
    const DUAL_STACK_GRACE: Duration = Duration::from_millis(250);

    type ReplyFn = unsafe extern "C" fn(
        DNSServiceRef,
        u32,
        u32,
        i32,
        *const c_char,
        *const libc::sockaddr,
        u32,
        *mut c_void,
    );

    extern "C" {
        fn DNSServiceGetAddrInfo(
            sd_ref: *mut DNSServiceRef,
            flags: u32,
            interface_index: u32,
            protocol: u32,
            hostname: *const c_char,
            callback: ReplyFn,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefSockFD(sd_ref: DNSServiceRef) -> c_int;
        fn DNSServiceProcessResult(sd_ref: DNSServiceRef) -> i32;
        fn DNSServiceRefDeallocate(sd_ref: DNSServiceRef);
    }

    struct ServiceGuard(DNSServiceRef);
    impl Drop for ServiceGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { DNSServiceRefDeallocate(self.0) };
            }
        }
    }

    #[derive(Default)]
    struct State {
        port: u16,
        v4: Vec<SocketAddr>,
        v6: Vec<SocketAddr>,
        done_v4: bool,
        done_v6: bool,
        more_coming: bool,
        timed_out: bool,
        fatal_error: i32,
        first_answer_at: Option<Instant>,
    }

    impl State {
        fn record(&mut self, addr: SocketAddr) {
            self.first_answer_at.get_or_insert_with(Instant::now);
            let list = match addr {
                SocketAddr::V4(_) => {
                    self.done_v4 = true;
                    &mut self.v4
                }
                SocketAddr::V6(_) => {
                    self.done_v6 = true;
                    &mut self.v6
                }
            };
            if !list.contains(&addr) {
                list.push(addr);
            }
        }
    }

    unsafe extern "C" fn on_addr(
        _: DNSServiceRef,
        flags: u32,
        if_idx: u32,
        err: i32,
        _: *const c_char,
        address: *const libc::sockaddr,
        _: u32,
        context: *mut c_void,
    ) {
        // SAFETY: DNS-SD calls this callback only from `DNSServiceProcessResult`, while `resolve`
        // waits and its `UnsafeCell<State>` is alive. The `UnsafeCell` permits the mutation, and
        // DNS-SD calls the callback on one thread at a time.
        let state = &mut *(*(context as *const UnsafeCell<State>)).get();
        state.more_coming = (flags & K_FLAGS_MORE_COMING) != 0;

        match err {
            K_ERR_NO_SUCH_RECORD => {
                let fam = (!address.is_null())
                    .then(|| std::ptr::read(std::ptr::addr_of!((*address).sa_family)) as i32);
                match fam {
                    Some(libc::AF_INET) => state.done_v4 = true,
                    Some(libc::AF_INET6) => state.done_v6 = true,
                    _ => (state.done_v4, state.done_v6) = (true, true),
                }
            }
            K_ERR_TIMEOUT => (state.timed_out, state.done_v4, state.done_v6) = (true, true, true),
            code if code != 0 => state.fatal_error = code,
            _ if (flags & K_FLAGS_ADD) == 0 || address.is_null() => {}
            _ => {
                // SAFETY: DNS-SD reports the size of this `sockaddr` in `sa_len`, and the pointer
                // is non-null here. Each address is read only after `sa_len` shows that it fits.
                let sa_len = std::ptr::read(std::ptr::addr_of!((*address).sa_len)) as usize;
                let sa_family = std::ptr::read(std::ptr::addr_of!((*address).sa_family)) as i32;
                if sa_family == libc::AF_INET && sa_len >= std::mem::size_of::<libc::sockaddr_in>()
                {
                    let sin = std::ptr::read_unaligned(address.cast::<libc::sockaddr_in>());
                    let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                    state.record(SocketAddr::new(IpAddr::V4(ip), state.port));
                } else if sa_family == libc::AF_INET6
                    && sa_len >= std::mem::size_of::<libc::sockaddr_in6>()
                {
                    let sin6 = std::ptr::read_unaligned(address.cast::<libc::sockaddr_in6>());
                    let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
                    let link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
                    let scope = if sin6.sin6_scope_id != 0 {
                        sin6.sin6_scope_id
                    } else if link_local && if_idx > 0 && if_idx < K_IFACE_SENTINEL_MIN {
                        if_idx
                    } else {
                        0
                    };
                    state.record(SocketAddr::V6(SocketAddrV6::new(ip, state.port, 0, scope)));
                }
            }
        }
    }

    /// The error for a resolution that the user stopped.
    fn cancelled() -> io::Error {
        io::Error::new(ErrorKind::Interrupted, "DNS resolution cancelled")
    }

    pub(super) fn resolve(host: &str, port: u16, timeout: Duration) -> io::Result<Vec<SocketAddr>> {
        if is_cancelled() {
            return Err(cancelled());
        }
        let chost = CString::new(host).map_err(|_| invalid("NUL byte in hostname"))?;
        let state = UnsafeCell::new(State {
            port,
            ..State::default()
        });
        let mut sd_ref: DNSServiceRef = std::ptr::null_mut();
        let err = unsafe {
            DNSServiceGetAddrInfo(
                &mut sd_ref,
                K_FLAGS_RETURN_INTERMEDIATES | K_FLAGS_TIMEOUT,
                0,
                K_PROTO_BOTH,
                chost.as_ptr(),
                on_addr,
                (&raw const state).cast::<c_void>().cast_mut(),
            )
        };
        if err != 0 {
            return Err(dnssd_error(host, err));
        }
        let guard = ServiceGuard(sd_ref);
        let fd = unsafe { DNSServiceRefSockFD(sd_ref) };
        if fd < 0 {
            return Err(io::Error::other(format!(
                "DNSServiceRefSockFD failed for {host}"
            )));
        }

        let overall = Instant::now() + timeout.max(Duration::from_millis(1));
        let sig_fd = cancel_fd();
        let nfds = if sig_fd >= 0 { 2 } else { 1 };
        loop {
            if is_cancelled() {
                return Err(cancelled());
            }
            let (first, more) = unsafe {
                let s = &*state.get();
                (s.first_answer_at, s.more_coming)
            };
            // After the first answer, wait only a short grace period for the other address family,
            // so that the request is not delayed by a provider that answers slowly.
            let deadline = match first {
                Some(at) if !more => overall.min(at + DUAL_STACK_GRACE),
                _ => overall,
            };
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                break;
            }
            let mut fds = [fd, sig_fd].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
            let pr = unsafe {
                libc::poll(
                    fds.as_mut_ptr(),
                    nfds,
                    rem.as_millis().clamp(1, i32::MAX as u128) as c_int,
                )
            };
            if pr < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if pr == 0 {
                break;
            }
            if nfds == 2 && fds[1].revents != 0 && is_cancelled() {
                return Err(cancelled());
            }
            if fds[0].revents == 0 {
                continue;
            }
            let perr = unsafe { DNSServiceProcessResult(sd_ref) };
            if perr != 0 {
                return Err(dnssd_error(host, perr));
            }
            let done = unsafe {
                let s = &*state.get();
                !s.more_coming && ((s.done_v4 && s.done_v6) || s.fatal_error != 0)
            };
            if done {
                break;
            }
        }
        drop(guard);
        let state = state.into_inner();
        if state.v4.is_empty() && state.v6.is_empty() {
            return Err(if state.fatal_error != 0 {
                dnssd_error(host, state.fatal_error)
            } else if state.done_v4 && state.done_v6 && !state.timed_out {
                io::Error::new(
                    ErrorKind::NotFound,
                    format!("failed to lookup address information for {host}: host not found"),
                )
            } else {
                io::Error::new(
                    ErrorKind::TimedOut,
                    format!("DNS lookup timed out for {host}"),
                )
            });
        }
        Ok(order_addresses(state.v6, state.v4, is_routable))
    }

    fn dnssd_error(host: &str, code: i32) -> io::Error {
        let (kind, detail) = match code {
            K_ERR_SERVICE_NOT_RUNNING => (ErrorKind::Other, "mDNSResponder service not running"),
            K_ERR_NO_SUCH_RECORD => (ErrorKind::NotFound, "no such record"),
            K_ERR_TIMEOUT => (ErrorKind::TimedOut, "timed out"),
            _ => (ErrorKind::Other, "DNS-SD error"),
        };
        io::Error::new(
            kind,
            format!("DNS lookup failed for {host}: {detail} ({code})"),
        )
    }

    /// Zero-packet kernel routing-table reachability probe via UDP `connect()`.
    fn is_routable(addr: &SocketAddr) -> bool {
        let bind_addr = match addr {
            SocketAddr::V4(_) => SocketAddr::from(([0u8; 4], 0)),
            SocketAddr::V6(_) => SocketAddr::from(([0u16; 8], 0)),
        };
        let Ok(sock) = std::net::UdpSocket::bind(bind_addr) else {
            return true;
        };
        if sock.connect(*addr).is_err() {
            return false;
        }
        if let SocketAddr::V6(v6) = addr {
            if (v6.ip().segments()[0] & 0xe000) == 0x2000 {
                if let Ok(SocketAddr::V6(local)) = sock.local_addr() {
                    let first = local.ip().segments()[0];
                    // A global address that the kernel reaches from a private or link-local source
                    // address is not usable from here.
                    return (first & 0xfe00) != 0xfc00 && (first & 0xffc0) != 0xfe80;
                }
            }
        }
        true
    }

    /// Order reachable addresses first (interleaving v6/v4) and keep unreachable ones at the tail
    /// so `web::resolve()` still validates every address returned by DNS.
    pub(super) fn order_addresses(
        v6: Vec<SocketAddr>,
        v4: Vec<SocketAddr>,
        routable: impl Fn(&SocketAddr) -> bool,
    ) -> Vec<SocketAddr> {
        let (ok_v6, bad_v6): (Vec<_>, Vec<_>) = v6.into_iter().partition(&routable);
        let (ok_v4, bad_v4): (Vec<_>, Vec<_>) = v4.into_iter().partition(&routable);
        let mut out = Vec::with_capacity(ok_v6.len() + ok_v4.len() + bad_v6.len() + bad_v4.len());
        let (mut i6, mut i4) = (ok_v6.into_iter(), ok_v4.into_iter());
        loop {
            match (i6.next(), i4.next()) {
                (None, None) => break,
                (a, b) => {
                    out.extend(a);
                    out.extend(b);
                }
            }
        }
        out.extend(bad_v4);
        out.extend(bad_v6);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_ip_literals_resolve_without_dns() {
        assert_eq!(
            resolve_netloc("127.0.0.1:8080").unwrap(),
            vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080)]
        );
        assert_eq!(
            resolve_netloc("[::1]:443").unwrap(),
            vec![SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 443)]
        );
        #[cfg(target_os = "macos")]
        {
            let scoped = resolve_netloc("[fe80::1%lo0]:443").unwrap();
            assert_eq!(scoped.len(), 1);
            match scoped[0] {
                SocketAddr::V6(v6) => {
                    assert_eq!(*v6.ip(), "fe80::1".parse::<Ipv6Addr>().unwrap());
                    assert_eq!(v6.port(), 443);
                    assert_ne!(v6.scope_id(), 0);
                }
                _ => panic!("expected IPv6"),
            }
        }
        assert!(resolve_netloc("no-port").is_err());
        assert!(resolve_netloc("[::1]:bad").is_err());
        assert!(resolve_host("", 443, Duration::from_secs(1)).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_dnssd_resolves_localhost_and_nxdomain_without_loading_frameworks() {
        use std::ffi::{c_char, CStr};

        extern "C" {
            fn _dyld_image_count() -> u32;
            fn _dyld_get_image_name(image_index: u32) -> *const c_char;
        }

        let before = unsafe { _dyld_image_count() };
        let addrs = resolve_netloc("localhost:443").unwrap();
        let nx = resolve_host("skein-nxdomain-test.invalid", 443, Duration::from_secs(5));
        let after = unsafe { _dyld_image_count() };

        assert!(
            addrs
                .iter()
                .any(|a| a.ip() == IpAddr::V4(Ipv4Addr::LOCALHOST)),
            "expected 127.0.0.1 in {addrs:?}"
        );
        assert!(nx.is_err(), "expected .invalid lookup to fail: {nx:?}");
        assert_eq!(
            before, after,
            "DNSServiceGetAddrInfo must not dynamically load additional images"
        );
        for i in 0..after {
            let name = unsafe { CStr::from_ptr(_dyld_get_image_name(i)) }.to_string_lossy();
            assert!(
                !name.contains("/Foundation.framework/")
                    && !name.contains("/Network.framework/")
                    && !name.contains("libnetwork.dylib")
                    && !name.contains("libswiftCore"),
                "unexpected framework loaded: {name}"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_address_ordering_puts_reachable_addresses_first_and_keeps_all_for_validation() {
        let v6_a: SocketAddr = "[2001:db8::1]:443".parse().unwrap();
        let v6_b: SocketAddr = "[2001:db8::2]:443".parse().unwrap();
        let v4_a: SocketAddr = "93.184.216.34:443".parse().unwrap();
        let v4_b: SocketAddr = "93.184.216.35:443".parse().unwrap();

        let ordered = macos::order_addresses(vec![v6_a, v6_b], vec![v4_a, v4_b], |a| a.is_ipv4());
        assert_eq!(ordered, vec![v4_a, v4_b, v6_a, v6_b]);

        let interleaved = macos::order_addresses(vec![v6_a, v6_b], vec![v4_a, v4_b], |_| true);
        assert_eq!(interleaved, vec![v6_a, v4_a, v6_b, v4_b]);
    }
}
