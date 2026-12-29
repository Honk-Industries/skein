//! Hostname resolution: macOS `DNSServiceGetAddrInfo()` (DNS-SD) without `Network.framework` or
//! `Foundation`, and native `ToSocketAddrs` on Linux and FreeBSD.

use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::time::Duration;

/// Default deadline for DNS resolution when the caller does not supply one.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Resolve `host:port` or `[ipv6]:port` for `ureq::AgentBuilder::resolver`.
pub fn resolve_netloc(netloc: &str) -> io::Result<Vec<SocketAddr>> {
    let (host, port) = parse_netloc(netloc)?;
    resolve_host(host, port, DEFAULT_TIMEOUT)
}

/// Resolve `host` and `port` within `timeout`.
///
/// Numeric IP literals (including bracketed IPv6 and `%scope_id`) are parsed directly without
/// contacting DNS. On macOS, hostnames resolve exclusively via Apple's public
/// `DNSServiceGetAddrInfo()` API (`libsystem_dnssd` inside `libSystem`), with no fallback to
/// `getaddrinfo()`. Other Unix targets use `std::net::ToSocketAddrs`.
pub fn resolve_host(host: &str, port: u16, timeout: Duration) -> io::Result<Vec<SocketAddr>> {
    let host = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    if host.is_empty() {
        return Err(io::Error::new(ErrorKind::InvalidInput, "empty hostname"));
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

fn parse_netloc(netloc: &str) -> io::Result<(&str, u16)> {
    let (host, port_str) = if let Some(rest) = netloc.strip_prefix('[') {
        rest.split_once("]:").ok_or_else(|| {
            io::Error::new(
                ErrorKind::InvalidInput,
                format!("invalid bracketed address: {netloc}"),
            )
        })?
    } else {
        netloc.rsplit_once(':').ok_or_else(|| {
            io::Error::new(
                ErrorKind::InvalidInput,
                format!("missing port in address: {netloc}"),
            )
        })?
    };
    let port: u16 = port_str.parse().map_err(|_| {
        io::Error::new(
            ErrorKind::InvalidInput,
            format!("invalid port in address: {netloc}"),
        )
    })?;
    Ok((host, port))
}

fn parse_ip_literal(host: &str, port: u16) -> io::Result<Option<SocketAddr>> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Ok(Some(SocketAddr::new(IpAddr::V4(ip), port)));
    }
    let (addr_part, scope_part) = match host.split_once('%') {
        Some((a, s)) => (a, Some(s)),
        None => (host, None),
    };
    let Ok(ip6) = addr_part.parse::<Ipv6Addr>() else {
        return Ok(None);
    };
    let scope_id = match scope_part {
        None => 0,
        Some(raw) => {
            if let Ok(num) = raw.parse::<u32>() {
                num
            } else {
                let cname = std::ffi::CString::new(raw).map_err(|_| {
                    io::Error::new(ErrorKind::InvalidInput, "NUL byte in IPv6 scope")
                })?;
                let idx = unsafe { libc::if_nametoindex(cname.as_ptr()) };
                if idx == 0 {
                    return Err(io::Error::new(
                        ErrorKind::InvalidInput,
                        format!("unknown IPv6 interface scope {raw:?}"),
                    ));
                }
                idx
            }
        }
    };
    Ok(Some(SocketAddr::V6(SocketAddrV6::new(
        ip6, port, 0, scope_id,
    ))))
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use crate::interrupt::{is_cancelled, wake_fd};
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::time::Instant;

    type DNSServiceRef = *mut c_void;
    type DNSServiceFlags = u32;
    type DNSServiceProtocol = u32;
    type DNSServiceErrorType = i32;

    const K_FLAGS_MORE_COMING: u32 = 0x1;
    const K_FLAGS_ADD: u32 = 0x2;
    const K_FLAGS_RETURN_INTERMEDIATES: u32 = 0x1000;
    const K_FLAGS_TIMEOUT: u32 = 0x10000;
    const K_PROTO_IPV4: u32 = 0x1;
    const K_PROTO_IPV6: u32 = 0x2;
    const K_IFACE_ANY: u32 = 0;
    const K_IFACE_LOCAL_ONLY: u32 = u32::MAX;

    const K_ERR_NO_ERROR: i32 = 0;
    const K_ERR_NO_SUCH_RECORD: i32 = -65554;
    const K_ERR_SERVICE_NOT_RUNNING: i32 = -65563;
    const K_ERR_TIMEOUT: i32 = -65568;

    /// Once one address family returns an answer, wait at most this long for the other family
    /// before returning the available addresses.
    const DUAL_STACK_GRACE: Duration = Duration::from_millis(250);

    type DNSServiceGetAddrInfoReply = unsafe extern "C" fn(
        sd_ref: DNSServiceRef,
        flags: DNSServiceFlags,
        interface_index: u32,
        error_code: DNSServiceErrorType,
        hostname: *const c_char,
        address: *const libc::sockaddr,
        ttl: u32,
        context: *mut c_void,
    );

    extern "C" {
        fn DNSServiceGetAddrInfo(
            sd_ref: *mut DNSServiceRef,
            flags: DNSServiceFlags,
            interface_index: u32,
            protocol: DNSServiceProtocol,
            hostname: *const c_char,
            callback: DNSServiceGetAddrInfoReply,
            context: *mut c_void,
        ) -> DNSServiceErrorType;
        fn DNSServiceRefSockFD(sd_ref: DNSServiceRef) -> c_int;
        fn DNSServiceProcessResult(sd_ref: DNSServiceRef) -> DNSServiceErrorType;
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

    unsafe extern "C" fn on_addr(
        _sd_ref: DNSServiceRef,
        flags: DNSServiceFlags,
        interface_index: u32,
        error_code: DNSServiceErrorType,
        _hostname: *const c_char,
        address: *const libc::sockaddr,
        _ttl: u32,
        context: *mut c_void,
    ) {
        let state = &mut *(context as *mut State);
        state.more_coming = (flags & K_FLAGS_MORE_COMING) != 0;

        if error_code == K_ERR_NO_SUCH_RECORD {
            if !address.is_null() {
                match (*address).sa_family as i32 {
                    libc::AF_INET => state.done_v4 = true,
                    libc::AF_INET6 => state.done_v6 = true,
                    _ => {
                        state.done_v4 = true;
                        state.done_v6 = true;
                    }
                }
            } else {
                state.done_v4 = true;
                state.done_v6 = true;
            }
            return;
        }
        if error_code == K_ERR_TIMEOUT {
            state.timed_out = true;
            state.done_v4 = true;
            state.done_v6 = true;
            return;
        }
        if error_code != K_ERR_NO_ERROR {
            state.fatal_error = error_code;
            return;
        }
        if (flags & K_FLAGS_ADD) == 0 || address.is_null() {
            return;
        }
        match (*address).sa_family as i32 {
            libc::AF_INET => {
                let sin = &*(address as *const libc::sockaddr_in);
                let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                let addr = SocketAddr::new(IpAddr::V4(ip), state.port);
                state.done_v4 = true;
                if state.first_answer_at.is_none() {
                    state.first_answer_at = Some(Instant::now());
                }
                if !state.v4.contains(&addr) {
                    state.v4.push(addr);
                }
            }
            libc::AF_INET6 => {
                let sin6 = &*(address as *const libc::sockaddr_in6);
                let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
                let is_link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
                let scope_id = if sin6.sin6_scope_id != 0 {
                    sin6.sin6_scope_id
                } else if is_link_local && interface_index != K_IFACE_LOCAL_ONLY {
                    interface_index
                } else {
                    0
                };
                let addr = SocketAddr::V6(SocketAddrV6::new(ip, state.port, 0, scope_id));
                state.done_v6 = true;
                if state.first_answer_at.is_none() {
                    state.first_answer_at = Some(Instant::now());
                }
                if !state.v6.contains(&addr) {
                    state.v6.push(addr);
                }
            }
            _ => {}
        }
    }

    pub(super) fn resolve(host: &str, port: u16, timeout: Duration) -> io::Result<Vec<SocketAddr>> {
        if is_cancelled() {
            return Err(io::Error::new(
                ErrorKind::Interrupted,
                "DNS resolution cancelled",
            ));
        }
        let chost = CString::new(host)
            .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "NUL byte in hostname"))?;
        let mut state = State {
            port,
            v4: Vec::new(),
            v6: Vec::new(),
            done_v4: false,
            done_v6: false,
            more_coming: false,
            timed_out: false,
            fatal_error: 0,
            first_answer_at: None,
        };
        let mut sd_ref: DNSServiceRef = std::ptr::null_mut();
        let err = unsafe {
            DNSServiceGetAddrInfo(
                &mut sd_ref,
                K_FLAGS_RETURN_INTERMEDIATES | K_FLAGS_TIMEOUT,
                K_IFACE_ANY,
                K_PROTO_IPV4 | K_PROTO_IPV6,
                chost.as_ptr(),
                on_addr,
                (&raw mut state).cast(),
            )
        };
        if err != K_ERR_NO_ERROR {
            return Err(dnssd_error(host, err));
        }
        let _guard = ServiceGuard(sd_ref);
        let fd = unsafe { DNSServiceRefSockFD(sd_ref) };
        if fd < 0 {
            return Err(io::Error::other(format!(
                "DNSServiceRefSockFD failed for {host}"
            )));
        }

        let overall_deadline = Instant::now() + timeout.max(Duration::from_millis(1));
        loop {
            if is_cancelled() {
                return Err(io::Error::new(
                    ErrorKind::Interrupted,
                    "DNS resolution cancelled",
                ));
            }
            let deadline = match state.first_answer_at {
                Some(at) if !state.more_coming => overall_deadline.min(at + DUAL_STACK_GRACE),
                _ => overall_deadline,
            };
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let wait_ms = remaining.as_millis().clamp(1, i32::MAX as u128) as c_int;
            let cancel_fd = wake_fd();
            let mut fds = [
                libc::pollfd {
                    fd,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: cancel_fd,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            let nfds = if cancel_fd >= 0 { 2 } else { 1 };
            let pr = unsafe { libc::poll(fds.as_mut_ptr(), nfds, wait_ms) };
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
                return Err(io::Error::new(
                    ErrorKind::Interrupted,
                    "DNS resolution cancelled",
                ));
            }
            if fds[0].revents == 0 {
                continue;
            }
            let perr = unsafe { DNSServiceProcessResult(sd_ref) };
            if perr != K_ERR_NO_ERROR {
                return Err(dnssd_error(host, perr));
            }
            if !state.more_coming && ((state.done_v4 && state.done_v6) || state.fatal_error != 0) {
                break;
            }
        }

        if state.v4.is_empty() && state.v6.is_empty() {
            if state.fatal_error != 0 {
                return Err(dnssd_error(host, state.fatal_error));
            }
            if state.done_v4 && state.done_v6 && !state.timed_out {
                return Err(io::Error::new(
                    ErrorKind::NotFound,
                    format!("failed to lookup address information for {host}: host not found"),
                ));
            }
            return Err(io::Error::new(
                ErrorKind::TimedOut,
                format!("DNS lookup timed out for {host}"),
            ));
        }

        Ok(order_addresses(state.v6, state.v4, is_routable))
    }

    fn dnssd_error(host: &str, code: i32) -> io::Error {
        let detail = match code {
            K_ERR_SERVICE_NOT_RUNNING => "mDNSResponder service not running",
            K_ERR_NO_SUCH_RECORD => "no such record",
            K_ERR_TIMEOUT => "timed out",
            _ => "DNS-SD error",
        };
        let kind = match code {
            K_ERR_TIMEOUT => ErrorKind::TimedOut,
            K_ERR_NO_SUCH_RECORD => ErrorKind::NotFound,
            _ => ErrorKind::Other,
        };
        io::Error::new(
            kind,
            format!("DNS lookup failed for {host}: {detail} ({code})"),
        )
    }

    /// Zero-packet kernel routing-table reachability probe via UDP `connect()`.
    /// Loads no frameworks and sends no network traffic.
    fn is_routable(addr: &SocketAddr) -> bool {
        match *addr {
            SocketAddr::V4(v4) => {
                let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
                if fd < 0 {
                    return true;
                }
                let sin = libc::sockaddr_in {
                    sin_len: std::mem::size_of::<libc::sockaddr_in>() as u8,
                    sin_family: libc::AF_INET as libc::sa_family_t,
                    sin_port: v4.port().to_be(),
                    sin_addr: libc::in_addr {
                        s_addr: u32::from_ne_bytes(v4.ip().octets()),
                    },
                    sin_zero: [0; 8],
                };
                let ok = unsafe {
                    libc::connect(
                        fd,
                        (&raw const sin).cast(),
                        std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
                    ) == 0
                };
                unsafe { libc::close(fd) };
                ok
            }
            SocketAddr::V6(v6) => {
                let fd = unsafe { libc::socket(libc::AF_INET6, libc::SOCK_DGRAM, 0) };
                if fd < 0 {
                    return true;
                }
                let mut sin6: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
                sin6.sin6_len = std::mem::size_of::<libc::sockaddr_in6>() as u8;
                sin6.sin6_family = libc::AF_INET6 as libc::sa_family_t;
                sin6.sin6_port = v6.port().to_be();
                sin6.sin6_addr = libc::in6_addr {
                    s6_addr: v6.ip().octets(),
                };
                sin6.sin6_scope_id = v6.scope_id();
                let rc = unsafe {
                    libc::connect(
                        fd,
                        (&raw const sin6).cast(),
                        std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
                    )
                };
                let ok = if rc != 0 {
                    false
                } else if (v6.ip().segments()[0] & 0xe000) == 0x2000 {
                    // For global unicast IPv6 destinations, deprioritize if the kernel only
                    // selected a ULA (fc00::/7) or link-local (fe80::/10) source address.
                    let mut local: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
                    let mut len = std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t;
                    if unsafe { libc::getsockname(fd, (&raw mut local).cast(), &mut len) } == 0 {
                        let src = Ipv6Addr::from(local.sin6_addr.s6_addr);
                        let first = src.segments()[0];
                        let is_ula = (first & 0xfe00) == 0xfc00;
                        let is_ll = (first & 0xffc0) == 0xfe80;
                        !is_ula && !is_ll
                    } else {
                        true
                    }
                } else {
                    true
                };
                unsafe { libc::close(fd) };
                ok
            }
        }
    }

    /// Order reachable addresses first (interleaving IPv6 and IPv4 when both are reachable) and
    /// keep unreachable addresses at the tail so callers such as `web::resolve` still validate
    /// every address returned by DNS.
    pub(super) fn order_addresses(
        v6: Vec<SocketAddr>,
        v4: Vec<SocketAddr>,
        routable: impl Fn(&SocketAddr) -> bool,
    ) -> Vec<SocketAddr> {
        let mut ok_v6 = Vec::new();
        let mut bad_v6 = Vec::new();
        for addr in v6 {
            if routable(&addr) {
                ok_v6.push(addr);
            } else {
                bad_v6.push(addr);
            }
        }
        let mut ok_v4 = Vec::new();
        let mut bad_v4 = Vec::new();
        for addr in v4 {
            if routable(&addr) {
                ok_v4.push(addr);
            } else {
                bad_v4.push(addr);
            }
        }
        let mut out = Vec::with_capacity(ok_v6.len() + ok_v4.len() + bad_v6.len() + bad_v4.len());
        let mut i6 = ok_v6.into_iter();
        let mut i4 = ok_v4.into_iter();
        loop {
            let a = i6.next();
            let b = i4.next();
            if a.is_none() && b.is_none() {
                break;
            }
            if let Some(addr) = a {
                out.push(addr);
            }
            if let Some(addr) = b {
                out.push(addr);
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

        // IPv6 unreachable, IPv4 reachable: IPv4 comes first, IPv6 preserved at tail.
        let ordered = macos::order_addresses(vec![v6_a, v6_b], vec![v4_a, v4_b], |a| a.is_ipv4());
        assert_eq!(ordered, vec![v4_a, v4_b, v6_a, v6_b]);

        // Both reachable: interleaved v6, v4, v6, v4.
        let interleaved = macos::order_addresses(vec![v6_a, v6_b], vec![v4_a, v4_b], |_| true);
        assert_eq!(interleaved, vec![v6_a, v4_a, v6_b, v4_b]);
    }
}
