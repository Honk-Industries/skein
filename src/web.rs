//! Reading public web pages, for subagents that were given permission to do so.
//!
//! Requesting an address discloses it to the site, so a model never supplies one. It selects a
//! number, which only the thread's journal can resolve to an address. Addresses are added to the
//! journal from the user's own messages and from pages that were read. A web subagent has none of
//! the user's data except its task, and the origin of the text in the task is checked before it is
//! sent (`words`).
//!
//! Each page is requested once, without cookies, credentials or identifying information. Its
//! content is untrusted. The conversion to text is done by `page` from the stored bytes. That
//! module could be replaced without gaining any additional authority.
//!
//! Remaining limitation: a site learns which of the numbered links a model selects. This is a
//! narrow channel, but it is not closed.

use crate::durability::{sha256_hex, ExclusiveLock};
use crate::interrupt;
use crate::journal::{now_ms, Record, Speaker, Thread, ToolResult};
use crate::page;
use crate::provider::ToolCall;
use crate::sandbox::PrivateFolder;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, DirBuilder};
use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::unix::fs::{symlink, DirBuilderExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The name of the tool that opens a page.
pub const NAME: &str = "open";
/// The maximum size of a page in bytes. The rest is not read, and the model is informed.
const MAX_PAGE_BYTES: u64 = 4 << 20;
/// The time limit for one request to a site.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// The number of redirects within one site that are followed.
const MAX_REDIRECTS: usize = 4;
/// The time limit for fetching a page, including redirects and waiting for other subagents.
const PAGE_TIMEOUT: Duration = Duration::from_secs(45);
/// The maximum number of concurrent requests to one site, across all subagents of a thread.
const MAX_REQUESTS_PER_SITE: u32 = 2;
/// The maximum delay requested by a site that is honored, in seconds.
const MAX_SITE_DELAY: u64 = 3600;
/// The maximum length of an address, in bytes.
const MAX_ADDRESS_BYTES: usize = 2000;
/// The number of seconds before a failed page is requested again, or a site after two consecutive
/// timeouts.
const FAILURE_DELAY: u64 = 30;
/// The maximum number of links per page that are numbered.
const MAX_LINKS: usize = 1000;
/// The maximum number of addresses taken from the user's messages. The most recent ones are used.
const MAX_USER_ADDRESSES: usize = 50;
/// The maximum length of the excerpt shown immediately, in bytes. The file contains the complete
/// text.
const MAX_EXCERPT_BYTES: usize = 4000;

// ---- addresses ----

/// A normalized public address. Only this module creates them, and never from text written by a
/// model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(String);

impl Address {
    /// Normalize an address, or explain why it cannot be opened.
    pub fn parse(raw: &str) -> Result<Self, String> {
        use crate::prompts::errors;
        let reject = |reason: &str| Err(format!("not opened: {reason}"));
        if raw.len() > MAX_ADDRESS_BYTES
            || raw
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        {
            return reject(&errors::web_url_too_long_or_invalid(MAX_ADDRESS_BYTES));
        }
        let scheme_len = |scheme: &str| {
            raw.get(..scheme.len())
                .filter(|prefix| prefix.eq_ignore_ascii_case(scheme))
                .map(str::len)
        };
        let Some(host_start) = scheme_len("https://").or_else(|| scheme_len("http://")) else {
            return reject(errors::WEB_URL_SCHEME_UNSUPPORTED);
        };
        let rest = &raw[host_start..];
        let (site, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        if site.contains('@') {
            return reject(errors::WEB_URL_USERINFO_DISALLOWED);
        }
        let site = site
            .strip_suffix(if host_start == 8 { ":443" } else { ":80" })
            .unwrap_or(site)
            .to_ascii_lowercase();
        let site = site.strip_suffix('.').unwrap_or(&site);
        check_site(site).map_err(|e| format!("not opened: {e}"))?;
        let path = path.split('#').next().unwrap_or("");
        let (path, query) = path.split_at(path.find('?').unwrap_or(path.len()));
        let mut normalized = format!("https://{site}{}", without_dots(path));
        for byte in query.bytes() {
            encode(&mut normalized, byte);
        }
        Ok(Self(normalized))
    }

    /// Resolve a link on this page. `None` if it cannot be opened or refers to the same page.
    fn join(&self, link: &str) -> Option<Self> {
        let link = link.trim();
        let whole = link
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|s| s.contains(':'));
        let (site, path) = self.0.split_at(8 + self.site().len());
        let path = path.split('?').next().unwrap_or("/");
        let to = match link.as_bytes().first()? {
            b'#' => return None,
            _ if whole => link.to_string(),
            b'/' if link.starts_with("//") => format!("https:{link}"),
            b'/' => format!("{site}{link}"),
            b'?' => format!("{site}{path}{link}"),
            _ => format!("{site}{}{link}", &path[..=path.rfind('/')?]),
        };
        Self::parse(&to.replace(' ', "%20")).ok()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The host name of the address, which always begins with `https://`.
    fn site(&self) -> &str {
        self.0[8..].split(['/', '?']).next().unwrap_or("")
    }

    /// The host name without a leading `www.`. Used to group addresses of the same site; it is not
    /// evidence of who operates the site.
    fn normalized_host(&self) -> &str {
        self.site().strip_prefix("www.").unwrap_or(self.site())
    }
}

/// Accept only public domain names in ASCII. An IP address does not identify the owner of a site,
/// and characters of other scripts can look like ASCII letters.
fn check_site(site: &str) -> Result<(), String> {
    /// Domain suffixes that name a private network.
    const OWN: [&str; 9] = [
        "local",
        "localhost",
        "localdomain",
        "internal",
        "intranet",
        "lan",
        "home",
        "corp",
        "arpa",
    ];
    let plain = |l: &str| {
        (1..=63).contains(&l.len())
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    let labels: Vec<&str> = site.split('.').collect();
    let last = labels.last().copied().unwrap_or("");
    if site.contains(':') {
        return Err(crate::prompts::errors::WEB_URL_NON_DEFAULT_PORT.into());
    }
    if site.len() > 253
        || !labels.iter().all(|l| plain(l))
        || labels.iter().any(|l| l.starts_with("xn--"))
    {
        return Err(crate::prompts::errors::WEB_URL_NON_ASCII_HOST.into());
    }
    if labels.len() < 2
        || last.len() < 2
        || !last.bytes().all(|b| b.is_ascii_lowercase())
        || OWN.contains(&last)
    {
        return Err(crate::prompts::errors::WEB_URL_NON_PUBLIC_HOST.into());
    }
    Ok(())
}

/// Percent-encode a byte that cannot appear in an address as it is.
fn encode(out: &mut String, b: u8) {
    if b.is_ascii_graphic() && !b"\"<>^`{|}".contains(&b) {
        out.push(b as char);
    } else {
        out.push_str(&format!("%{b:02X}"));
    }
}

/// Remove `.` and `..` from a path. Servers treat the result as equivalent to the original.
fn without_dots(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let all: Vec<&str> = path.split('/').skip(1).collect();
    for (i, part) in all.iter().enumerate() {
        let last = i + 1 == all.len();
        // Servers treat the encoded form as equivalent.
        match part.to_ascii_lowercase().replace("%2e", ".").as_str() {
            dots @ ("." | "..") => {
                if dots == ".." {
                    parts.pop();
                }
                if last {
                    parts.push("");
                }
            }
            _ => parts.push(part),
        }
    }
    let mut out = String::from("/");
    parts.join("/").bytes().for_each(|b| encode(&mut out, b));
    out
}

/// The addresses contained in a text. An address within another one, as used by web archives, is
/// part of the outer one.
pub fn written(text: &str) -> Vec<Address> {
    let mut out: Vec<Address> = Vec::new();
    let mut seen = HashSet::new();
    let mut end = 0;
    for (at, _) in text.match_indices("http") {
        let rest = &text[at..];
        let before = text[..at].chars().next_back();
        let is_one = rest.starts_with("https://") || rest.starts_with("http://");
        if !is_one
            || before.is_some_and(char::is_alphanumeric)
            || at < end && matches!(before, Some('/' | '='))
        {
            continue;
        }
        let ends =
            |c: char| c.is_whitespace() || c.is_control() || "<>\"'`|\\⟦⟧“”„‘’«»".contains(c);
        let long = (0..=rest.len().min(MAX_ADDRESS_BYTES + 1))
            .rev()
            .find(|i| rest.is_char_boundary(*i))
            .unwrap_or(0);
        let mut address = rest[..long].split(ends).next().unwrap_or("");
        address = address.split(",http").next().unwrap_or(address);
        end = at + address.len();
        // A closing bracket at the end belongs to the sentence, unless the address contains the
        // opening one.
        let count = |c: char| address.matches(c).count() as i64;
        let mut open = [
            count('(') - count(')'),
            count('[') - count(']'),
            count('{') - count('}'),
        ];
        while let Some(last) = address.chars().next_back() {
            match ")]}".find(last) {
                Some(kind) if open[kind] < 0 => open[kind] += 1,
                None if ".,;:!?*_…".contains(last) => {}
                _ => break,
            }
            address = &address[..address.len() - last.len_utf8()];
        }
        if let Ok(new) = Address::parse(address) {
            if seen.insert(new.0.clone()) {
                out.push(new);
            }
        }
    }
    out
}

// ---- link numbers ----

/// The addresses that a thread can open, in the order of their numbers, starting at 1.
pub(crate) fn known(t: &Thread) -> Vec<&str> {
    t.records
        .iter()
        .flat_map(new_in)
        .map(String::as_str)
        .collect()
}

/// The addresses that are numbered by a record.
pub(crate) fn new_in(r: &Record) -> &[String] {
    match r {
        Record::Say { offers, .. } => offers,
        Record::Page { links, .. } | Record::Search { links, .. } => links,
        _ => &[],
    }
}

/// The address to which a call of `open` refers.
pub fn requested_address<'a>(arguments: &str, known: &[&'a str]) -> Option<&'a str> {
    let arguments: Value = serde_json::from_str(arguments).ok()?;
    let number = usize::try_from(arguments["number"].as_u64()?).ok()?;
    known.get(number.checked_sub(1)?).copied()
}

/// The addresses in a message that a web subagent may open, if the user wrote them in this thread
/// or in that of its lead. Only new addresses are returned.
pub(crate) fn new_user_addresses(
    thread: &Thread,
    by: Option<Speaker>,
    text: &str,
    of_lead: &[String],
) -> Vec<String> {
    if !thread.terms().is_some_and(|terms| terms.access.web) {
        return Vec::new();
    }
    let own = by.is_none_or(|b| b == Speaker::Owner);
    let own = if own { written(text) } else { Vec::new() }.into_iter();
    let all = own.chain(of_lead.iter().filter_map(|a| Address::parse(a).ok()));
    let known = known(thread);
    all.map(|a| a.0)
        .filter(|a| !known.contains(&a.as_str()))
        .collect()
}

/// The addresses that the user wrote in this thread. Piped input is not included.
pub(crate) fn user_addresses(thread: &Thread) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for record in &thread.records {
        if let Record::Say {
            text,
            by: None | Some(Speaker::Owner),
            ..
        } = record
        {
            for address in written(text) {
                let address = address.0;
                out.retain(|existing| *existing != address);
                out.push(address);
            }
        }
    }
    out.split_off(out.len().saturating_sub(MAX_USER_ADDRESSES))
}

/// The text that informs a subagent of these addresses. `before`: the number of addresses already
/// numbered.
pub(crate) fn describe_addresses(
    offers: &[String],
    before: usize,
    version: crate::prompts::PromptVersion,
) -> String {
    let [a, b] = page::MARKS;
    let all = offers
        .iter()
        .enumerate()
        .map(|(i, o)| format!("\n{a}{}{b} {o}", before + i + 1))
        .collect::<String>();
    format!(
        "{}{all}",
        crate::prompts::runtime::user_urls_prefix(version)
    )
}

/// The links of one page, with their existing or new numbers.
pub struct Links {
    page: Address,
    /// The address against which relative links are resolved.
    base: Address,
    /// The number of each address that is known.
    numbers: HashMap<String, usize>,
    /// The addresses that were numbered before this page.
    known: Vec<String>,
    /// The addresses that this page numbered.
    new: Vec<String>,
}

impl Links {
    /// Number the links of a page, starting after the addresses that are already known.
    pub fn new(page: Address, known: Vec<String>) -> Self {
        let numbers = known
            .iter()
            .enumerate()
            .map(|(i, k)| (k.clone(), i + 1))
            .collect();
        Self {
            base: page.clone(),
            page,
            numbers,
            known,
            new: Vec::new(),
        }
    }

    /// Resolve relative links against this address.
    pub(crate) fn based_on(&mut self, link: &str) {
        self.base = self.page.join(link).unwrap_or(self.base.clone());
    }

    /// The number of a link on this page, or `None` if it cannot be opened or the limit is reached.
    pub(crate) fn number(&mut self, link: &str) -> Option<usize> {
        let to = self.base.join(link).filter(|a| *a != self.page)?.0;
        if let Some(n) = self.numbers.get(&to) {
            return Some(*n);
        }
        if self.new.len() >= MAX_LINKS {
            return None;
        }
        self.new.push(to.clone());
        let number = self.known.len() + self.new.len();
        self.numbers.insert(to, number);
        Some(number)
    }

    /// The address with this number.
    fn of(&self, number: usize) -> &str {
        self.known
            .iter()
            .chain(&self.new)
            .nth(number - 1)
            .map_or("", String::as_str)
    }
}

// ---- requests ----

/// Whether an IP address is globally reachable, and not part of a private or reserved network.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(address) => {
            let [first, second, third, _] = address.octets();
            !(address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_documentation())
                && !matches!(
                    (first, second, third),
                    (0 | 224.., ..) | (100, 64..=127, _) | (198, 18 | 19, _)
                )
                && !matches!((first, second, third), (192, 0, 0) | (192, 88, 99))
        }
        IpAddr::V6(address) => {
            let segments = address.segments();
            if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                // NAT64, which IPv6-only networks use to reach IPv4 addresses.
                let ipv4 = Ipv4Addr::from(((segments[6] as u32) << 16) | segments[7] as u32);
                return is_public(ipv4.into());
            }
            // Global unicast addresses, except for ranges that embed an IPv4 address or are
            // reserved for documentation.
            segments[0] & 0xe000 == 0x2000
                && !(segments[0] == 0x2001 && (segments[1] < 0x200 || segments[1] == 0xdb8))
                && segments[0] != 0x2002
                && !(segments[0] == 0x3fff && segments[1] < 0x1000)
                && ip != Ipv6Addr::UNSPECIFIED
        }
    }
}

/// Resolve the host name of a site once. If any of its addresses is not public, the request is
/// rejected, because it could be used to access the local network.
fn resolve(site: &str, timeout: Duration) -> Result<Vec<SocketAddr>, String> {
    let addrs = match pretend().map(|p| p.numbers(site)) {
        Some(addrs) => addrs,
        None => crate::dns::resolve_host(site, 443, timeout)
            .map_err(|error| crate::prompts::errors::web_dns_failed(site, &error))?,
    };
    match addrs.iter().find(|addr| !is_public(addr.ip())) {
        _ if addrs.is_empty() => Err(crate::prompts::errors::web_dns_empty(site)),
        Some(addr) => Err(crate::prompts::errors::web_non_public_ip(site, addr.ip())),
        None => Ok(addrs),
    }
}

/// The simulated web used by the tests, which is a local program. Not included in release builds.
struct Pretend {
    at: SocketAddr,
    names: Value,
}

/// The simulated web that the tests configure in the environment.
#[cfg(debug_assertions)]
fn pretend() -> Option<Pretend> {
    let value: Value = serde_json::from_str(&std::env::var("SKEIN_PRETEND_WEB").ok()?).ok()?;
    Some(Pretend {
        at: value["at"].as_str()?.parse().ok()?,
        names: value["names"].clone(),
    })
}

/// Release builds cannot use the simulated web, so that no environment variable can redirect a
/// request.
#[cfg(not(debug_assertions))]
fn pretend() -> Option<Pretend> {
    None
}

impl Pretend {
    /// Some names resolve to a different address each time.
    fn numbers(&self, site: &str) -> Vec<SocketAddr> {
        static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let count = ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let own = json!(["93.184.215.14"]);
        let all = self
            .names
            .get(site)
            .unwrap_or(&own)
            .as_array()
            .cloned()
            .unwrap_or_default();
        let all = all
            .get(count % all.len().max(1))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or(all);
        all.iter()
            .filter_map(|ip| Some(SocketAddr::new(ip.as_str()?.parse().ok()?, 443)))
            .collect()
    }
}

/// The response of a site: a page, or a redirect to another site.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FetchedPage {
    /// The addresses that were requested, ending with that of the page.
    way: Vec<String>,
    at: u64,
    /// The content type that the site reported.
    kind: String,
    /// The date according to the site.
    dated: Option<String>,
    /// A redirect to another site, which was not followed.
    elsewhere: Option<String>,
    /// Whether the page was larger than the limit.
    cut: bool,
    #[serde(skip)]
    body: Vec<u8>,
}

/// The response of a site to one request.
struct Reply {
    status: u16,
    /// The address to which the site redirects, if it does.
    to: Option<String>,
    /// The delay that the site requests, in seconds.
    wait: Option<u64>,
    /// The content type, in lowercase.
    kind: String,
    /// The date that the site reports for the page.
    dated: Option<String>,
    body: Vec<u8>,
}

/// The URL and the client for one request to a public address, and the IP addresses of its site.
/// The client connects only to these addresses, which were checked, without resolving the name
/// again.
fn pinned_client(
    address: &Address,
    time: Duration,
) -> Result<(String, ureq::Agent, Vec<SocketAddr>), String> {
    let numbers = resolve(address.site(), time)?;
    let (url, to) = match pretend() {
        Some(p) => (address.0.replacen("https", "http", 1), vec![p.at]),
        None => (address.0.clone(), numbers.clone()),
    };
    let agent = ureq::AgentBuilder::new()
        .resolver(move |_: &str| Ok(to.clone()))
        .redirects(0)
        .try_proxy_from_env(false)
        .timeout(time)
        .build();
    Ok((url, agent, numbers))
}

/// Request a page once.
fn ask(address: &Address, left: Duration) -> Result<Reply, String> {
    let site = address.site();
    let (url, agent, numbers) = pinned_client(address, REQUEST_TIMEOUT.min(left))?;
    let mut request = agent
        .get(&url)
        .set("User-Agent", "Mozilla/5.0 (compatible; skein)")
        .set(
            "Accept",
            "text/markdown, text/html;q=0.9, text/plain;q=0.8, */*;q=0.1",
        );
    if pretend().is_some() {
        request = request.set("X-Number", &numbers[0].ip().to_string());
    }
    let reply = match request.call() {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        // The error message can contain the address, which is already known.
        Err(ureq::Error::Transport(t)) => {
            return Err(crate::prompts::errors::web_transport_error(site, t.kind()));
        }
    };
    let head = |name: &str| {
        reply
            .header(name)
            .map(|v| v.chars().filter(|c| !c.is_control()).take(2000).collect())
    };
    if head("Content-Encoding")
        .is_some_and(|e: String| !e.is_empty() && !e.eq_ignore_ascii_case("identity"))
    {
        return Err(crate::prompts::errors::web_compressed_response(site));
    }
    let mut out = Reply {
        status: reply.status(),
        to: head("Location"),
        wait: head("Retry-After").and_then(|w: String| w.trim().parse().ok()),
        kind: head("Content-Type")
            .unwrap_or_default()
            .to_ascii_lowercase(),
        dated: head("Last-Modified"),
        body: Vec::new(),
    };
    if (200..300).contains(&out.status) {
        let read = reply
            .into_reader()
            .take(MAX_PAGE_BYTES + 1)
            .read_to_end(&mut out.body);
        read.map_err(|error| crate::prompts::errors::web_connection_closed(site, error))?;
    }
    Ok(out)
}

/// The HTTP status, the requested delay and the body of a response.
type Answer = (u16, Option<u64>, Vec<u8>);

/// Send one request to a service configured by the user, with the key in a header. If there is no
/// response, the error includes whether the request was sent.
pub(crate) fn post(
    url: &str,
    (name, key): (&str, &str),
    body: &Value,
    left: Duration,
    largest: usize,
) -> Result<Answer, (bool, String)> {
    let address = Address::parse(url).map_err(|e| (false, e))?;
    let site = address.site();
    let (url, agent, _) = pinned_client(&address, left).map_err(|e| (false, e))?;
    let request = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("User-Agent", "skein")
        .set(name, key);
    let reply = match request.send_bytes(body.to_string().as_bytes()) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(t)) => {
            let sent = !matches!(
                t.kind(),
                ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed
            );
            return Err((
                sent,
                crate::prompts::errors::web_transport_error(site, t.kind()),
            ));
        }
    };
    let (status, wait) = (
        reply.status(),
        reply
            .header("Retry-After")
            .and_then(|w| w.trim().parse().ok()),
    );
    let mut raw = Vec::new();
    let read = reply
        .into_reader()
        .take(largest as u64 + 1)
        .read_to_end(&mut raw);
    read.map_err(|e| {
        (
            true,
            crate::prompts::errors::web_connection_closed(site, e.kind()),
        )
    })?;
    if raw.len() > largest {
        return Err((
            true,
            crate::prompts::errors::web_response_too_large(site, largest),
        ));
    }
    Ok((status, wait, raw))
}

// ---- shared pages ----

/// The directory in which the subagents of one lead share fetched pages, so that no page is
/// requested twice. It is stored with the lead's thread and lasts for one turn. No process manages
/// it: access is coordinated by file locks, which the operating system releases when their holder
/// exits.
pub struct PageCache {
    dir: PathBuf,
    here: Option<ExclusiveLock>,
}

impl PageCache {
    /// `thread`: the directory of the lead.
    pub fn open(thread: &Path) -> Result<Self, String> {
        let dir = thread.join("web");
        let bad = |e: io::Error| format!("the folder for pages: {e}");
        for _ in 0..100 {
            // If the directory is not in use, its contents were left behind by a process that was
            // killed.
            sweep(&dir).map_err(bad)?;
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)
                .map_err(bad)?;
            let here = ExclusiveLock::try_folder(&dir, false)
                .or_else(none_if_missing)
                .map_err(bad)?;
            // Another process may be deleting the directory or may just have done so.
            if let Some(here) = here.filter(|h| h.is(&dir)) {
                return Ok(Self {
                    dir,
                    here: Some(here),
                });
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("the folder for pages is not free".into())
    }

    /// Wait for a lock. If it is acquired after the deadline, the result would no longer be used,
    /// so nothing is requested.
    pub(crate) fn lock(&self, name: &str, until: Instant) -> Result<ExclusiveLock, String> {
        let file = self.dir.join(format!("{name}.lock"));
        let held =
            ExclusiveLock::acquire(&file).map_err(|error| format!("wait for a page: {error}"))?;
        if Instant::now() >= until {
            Err(crate::prompts::errors::WEB_LOCK_TIMED_OUT.into())
        } else {
            Ok(held)
        }
    }

    /// The file of this name in the shared directory.
    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Write a file atomically for all subagents that share the directory.
    pub(crate) fn keep(&self, name: &str, what: &[u8]) -> io::Result<()> {
        let new = self.file(&format!("{name}.new"));
        fs::write(&new, what)?;
        fs::rename(new, self.file(name))
    }

    /// Register a directory outside this one, so that it is deleted even if the process that
    /// created it is killed.
    pub(crate) fn register(&self, folder: &PrivateFolder) -> Result<(), String> {
        let name = folder.0.file_name().ok_or("a folder without a name")?;
        symlink(&folder.0, self.dir.join(name)).map_err(|e| format!("the folder for pages: {e}"))
    }

    /// Get a page, either from this directory (`true`) or from its site. If another subagent is
    /// already requesting it, wait for the result.
    fn get(&self, address: &Address, until: Instant) -> Result<(FetchedPage, bool), String> {
        let name = &sha256_hex(address.0.as_bytes())[..32];
        let _turn = self.lock(name, until)?;
        let file = self.dir.join(name);
        if let Some(got) = read(&file) {
            return Ok((got, true));
        }
        let not = self.dir.join(format!("{name}-not"));
        if let Some(why) = blocked_until(&not) {
            return Err(why.0);
        }
        let got = self.fetch(address, until);
        match &got {
            // If neither can be written, the next subagent requests the page again. Nothing else is
            // affected.
            Ok(got) => drop(write(&file, got)),
            // Report the failure to subagents that waited for this page, unless it was only caused
            // by this subagent's deadline.
            Err(why) if Instant::now() < until && blocked_until(&self.until(address)).is_none() => {
                block_until(&not, now_ms() / 1000 + FAILURE_DELAY, why)
            }
            Err(_) => {}
        }
        got.map(|got| (got, false))
    }

    /// Fetch a page, following redirects within the same site.
    fn fetch(&self, address: &Address, until: Instant) -> Result<FetchedPage, String> {
        let mut at = address.clone();
        let mut way = Vec::new();
        while way.len() <= MAX_REDIRECTS {
            // Another subagent may have reached this address through a different redirect.
            let here = self.dir.join(&sha256_hex(at.0.as_bytes())[..32]);
            if let Some(got) = read(&here).filter(|_| !way.is_empty()) {
                way.extend(got.way);
                return Ok(FetchedPage { way, ..got });
            }
            way.push(at.0.clone());
            let reply = self.ask(&at, until)?;
            let to = reply
                .to
                .as_deref()
                .filter(|_| matches!(reply.status, 301 | 302 | 303 | 307 | 308));
            let to = to
                .map(|to| {
                    at.join(to)
                        .ok_or(crate::prompts::errors::WEB_INVALID_REDIRECT_TARGET)
                })
                .transpose()?;
            let elsewhere = to
                .as_ref()
                .filter(|t| t.normalized_host() != address.normalized_host())
                .map(|t| t.0.clone());
            match to {
                Some(to) if elsewhere.is_none() => {
                    at = to;
                    continue;
                }
                None if !(200..300).contains(&reply.status) => {
                    return Err(format!("HTTP {}", reply.status))
                }
                _ => {}
            }
            let cut = reply.body.len() as u64 > MAX_PAGE_BYTES;
            let mut got = FetchedPage {
                way,
                at: now_ms(),
                kind: reply.kind,
                dated: reply.dated,
                elsewhere,
                cut,
                body: reply.body,
            };
            got.body.truncate(MAX_PAGE_BYTES as usize);
            if got.way.len() > 1 {
                let _ = write(
                    &here,
                    &FetchedPage {
                        way: got.way.last().cloned().into_iter().collect(),
                        ..got.clone()
                    },
                );
            }
            return Ok(got);
        }
        Err(crate::prompts::errors::web_redirect_limit_exceeded(
            MAX_REDIRECTS,
        ))
    }

    /// The file that records until when no requests are sent to this site.
    fn until(&self, address: &Address) -> PathBuf {
        self.dir.join(format!(
            "{}-until",
            &sha256_hex(address.normalized_host().as_bytes())[..32]
        ))
    }

    /// Acquire one of the request slots of a site, preferably a free one.
    fn lock_site(&self, site: &str, until: Instant) -> Result<ExclusiveLock, String> {
        let own = std::process::id() % MAX_REQUESTS_PER_SITE;
        for slot in 0..MAX_REQUESTS_PER_SITE {
            let slot = (own + slot) % MAX_REQUESTS_PER_SITE;
            let free = ExclusiveLock::try_acquire(&self.dir.join(format!("{site}-{slot}.lock")));
            if let Some(lock) = free.map_err(|error| format!("wait for a page: {error}"))? {
                return Ok(lock);
            }
        }
        self.lock(&format!("{site}-{own}"), until)
    }

    /// Send a request, respecting the limit for concurrent requests and any delay requested by the
    /// site or caused by timeouts.
    fn ask(&self, address: &Address, by: Instant) -> Result<Reply, String> {
        let site = &sha256_hex(address.normalized_host().as_bytes())[..32];
        let _lock = self.lock_site(site, by)?;
        let (until, silent) = (self.until(address), self.dir.join(format!("{site}-silent")));
        let now = now_ms() / 1000;
        if let Some((reason, until_sec)) = blocked_until(&until) {
            return Err(crate::prompts::errors::web_host_backoff(
                &reason,
                &crate::engine::counted(until_sec - now, "second"),
            ));
        }
        let pause_host = |reason: String, seconds: u64| {
            block_until(&until, now_ms() / 1000 + seconds, &reason);
            crate::prompts::errors::web_host_backoff(
                &reason,
                &crate::engine::counted(seconds, "second"),
            )
        };
        let began = Instant::now();
        let reply = match ask(address, by.saturating_duration_since(began)) {
            Ok(reply) => reply,
            Err(e) if began.elapsed() < REQUEST_TIMEOUT => return Err(e),
            Err(e) if silent.exists() => {
                let _ = fs::remove_file(&silent);
                pause_host(
                    crate::prompts::errors::web_host_repeated_timeouts(address.site()),
                    FAILURE_DELAY,
                );
                return Err(e);
            }
            Err(e) => {
                let _ = fs::write(&silent, "");
                return Err(e);
            }
        };
        let _ = fs::remove_file(&silent);
        if matches!(reply.status, 429 | 503) {
            let wait = reply.wait.unwrap_or(FAILURE_DELAY).clamp(1, MAX_SITE_DELAY);
            return Err(pause_host(
                crate::prompts::errors::web_host_rate_limited(address.site(), reply.status),
                wait,
            ));
        }
        Ok(reply)
    }
}

/// Record a condition that applies until the given time to all subagents sharing these pages.
pub(crate) fn block_until(file: &Path, until: u64, what: &str) {
    let _ = fs::write(file, format!("{until} {what}"));
}

/// When the condition that `block_until` recorded ends, and why.
pub(crate) fn blocked_until(file: &Path) -> Option<(String, u64)> {
    let said = fs::read_to_string(file).ok()?;
    let (until, what) = said.split_once(' ')?;
    let until: u64 = until.parse().ok()?;
    (until > now_ms() / 1000).then(|| (what.to_string(), until))
}

impl Drop for PageCache {
    /// The last user deletes the directory.
    fn drop(&mut self) {
        self.here = None;
        let _ = sweep(&self.dir);
    }
}

/// `None` if the file does not exist, and an error for any other failure.
fn none_if_missing<T>(e: io::Error) -> io::Result<Option<T>> {
    if e.kind() == io::ErrorKind::NotFound {
        return Ok(None);
    }
    Err(e)
}

/// Delete a page directory that is not in use, and the directories registered in it.
fn sweep(dir: &Path) -> io::Result<()> {
    let Some(_alone) = ExclusiveLock::try_folder(dir, true)
        .or_else(none_if_missing)?
        .filter(|lock| lock.is(dir))
    else {
        return Ok(());
    };
    let temp = fs::canonicalize(std::env::temp_dir())?;
    for entry in fs::read_dir(dir)?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("skein-"))
    {
        // Use the name of the entry instead of trusting the target of the link.
        let folder = temp.join(entry.file_name());
        if fs::read_link(entry.path()).is_ok_and(|target| target == folder)
            && folder
                .symlink_metadata()
                .is_ok_and(|metadata| metadata.is_dir())
        {
            drop(PrivateFolder(folder));
        }
    }
    fs::remove_dir_all(dir)
}

/// Write a page so that another subagent reads either all of it or none.
fn write(file: &Path, got: &FetchedPage) -> io::Result<()> {
    let new = file.with_extension("new");
    fs::write(
        &new,
        [
            serde_json::to_vec(&(got.body.len(), got))?.as_slice(),
            b"\n",
            &got.body,
        ]
        .concat(),
    )?;
    fs::rename(new, file)
}

/// Read a page, or `None` if it was not written completely.
fn read(file: &Path) -> Option<FetchedPage> {
    let raw = fs::read(file).ok()?;
    let ends = raw.iter().position(|b| *b == b'\n')?;
    let (long, got): (usize, FetchedPage) = serde_json::from_slice(&raw[..ends]).ok()?;
    let body = raw[ends + 1..].to_vec();
    // A truncated page must not be mistaken for a complete one.
    (body.len() == long).then_some(FetchedPage { body, ..got })
}

// ---- opening a page ----

/// `has_search`: whether the subagent also has the `search` tool.
pub fn tool_schema(has_search: bool) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": NAME,
            "description": crate::prompts::tools::open_tool_description(has_search),
            "parameters": {
                "type": "object",
                "additionalProperties": false,
                "required": ["number"],
                "properties": {
                    "number": {"type": "integer", "minimum": 1},
                    "look_for": {"type": "string", "description": crate::prompts::tools::OPEN_LOOK_FOR_DESCRIPTION}
                }
            }
        }
    })
}

/// The arguments of a call of `open`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    number: usize,
    #[serde(default)]
    look_for: Option<String>,
}

/// Whether these arguments are a call of `open`.
pub fn is_call(arguments: &str) -> bool {
    serde_json::from_str::<Args>(arguments).is_ok()
}

/// Open a page. Also returns the record to write before the result, with the text and the newly
/// numbered links.
pub(crate) fn open(
    t: &Thread,
    page_cache: &Arc<PageCache>,
    call: &ToolCall,
    id: &str,
    left: Duration,
) -> (ToolResult, Option<Record>) {
    let said = |ran: bool, error: Option<String>, mut content: Value| {
        if let Some(e) = &error {
            content["error"] = json!(e);
        }
        ToolResult {
            ran,
            error,
            content: content.to_string(),
            used: None,
        }
    };
    let args: Args = match serde_json::from_str(&call.function.arguments) {
        Ok(args) => args,
        Err(e) => {
            return (
                said(
                    false,
                    Some(format!("invalid_tool_arguments: {e}")),
                    json!({}),
                ),
                None,
            )
        }
    };
    let known = known(t);
    let Some(Ok(address)) = args
        .number
        .checked_sub(1)
        .and_then(|n| known.get(n))
        .map(|a| Address::parse(a))
    else {
        let error = crate::prompts::errors::web_invalid_link_number(args.number, known.len());
        return (said(false, Some(error), json!({})), None);
    };
    let (page_cache, to, time) = (
        Arc::clone(page_cache),
        address.clone(),
        PAGE_TIMEOUT.min(left),
    );
    let began = Instant::now();
    let until = began + time;
    let (got, shared) = match interrupt::run_cancellable(move || page_cache.get(&to, until), time) {
        Ok(Ok(got)) => got,
        Err(e) if left > PAGE_TIMEOUT && e.starts_with("timed_out") => {
            let error = crate::prompts::errors::web_slot_timeout(address.site());
            return (said(true, Some(error), json!({"address": address.0})), None);
        }
        Ok(Err(e)) | Err(e) => return (said(true, Some(e), json!({"address": address.0})), None),
    };
    let [open_mark, close_mark] = page::MARKS;
    let number = args.number;
    let page = Address(got.way.last().cloned().unwrap_or(address.0));
    let known: Vec<String> = known.iter().map(|k| k.to_string()).collect();
    let record = |text: page::Text, links: Vec<String>, got: &FetchedPage| Record::Page {
        id: id.to_string(),
        number: number as u64,
        way: got.way.clone(),
        read_at: got.at,
        shared,
        sha256: sha256_hex(&got.body),
        bytes: got.body.len() as u64,
        hidden: text.hidden,
        dated: got.dated.clone(),
        title: text.title,
        text: text.text,
        links,
    };
    if let Some(target) = &got.elsewhere {
        let mut links = Links::new(page, known);
        let Some(link_number) = links.number(target) else {
            return (
                said(
                    true,
                    Some(crate::prompts::errors::WEB_CROSS_SITE_REDIRECT_BLOCKED.into()),
                    json!({}),
                ),
                None,
            );
        };
        let content = json!({"output": crate::prompts::errors::web_cross_site_redirect_notice(
            open_mark,
            link_number,
            close_mark,
            target,
        )});
        return (
            said(true, None, content),
            Some(record(page::Text::default(), links.new, &got)),
        );
    }
    let wanted = task(t).to_string() + " " + args.look_for.as_deref().unwrap_or("");
    let from = page.clone();
    // Conversion runs in its own thread, so that it can be canceled and is subject to the deadline,
    // whatever the page contains.
    let work = move || read_it(&got, from, known, &wanted).map(|r| (r, got));
    let ((mut text, links, output, headings), got) =
        match interrupt::run_cancellable(work, left.saturating_sub(began.elapsed())) {
            Ok(Ok(read)) => read,
            Ok(Err(e)) | Err(e) => return (said(true, Some(e), json!({"address": page.0})), None),
        };
    let mut content = json!({
        "file": format!("{number}.txt"),
        "address": page.0,
        "read": utc(got.at),
        "output": output,
    });
    let mut set_optional = |key: &str, value: Option<String>| {
        if let Some(value) = value {
            content[key] = json!(value);
        }
    };
    set_optional("title", text.title.clone());
    set_optional("last_modified", got.dated.clone());
    set_optional("headings", Some(headings).filter(|o| !o.is_empty()));
    set_optional(
        "truncation",
        got.cut
            .then(|| crate::prompts::errors::web_truncated_notice(MAX_PAGE_BYTES)),
    );
    let mut warnings = Vec::new();
    if text.text.len() < 400 && got.body.len() > 8 * text.text.len() + 1000 {
        warnings.push(crate::prompts::errors::WEB_SCRIPT_RENDERED_WARNING.to_string());
    }
    // For large directories, GitHub includes only some of the names in the HTML and the complete
    // list as data for scripts.
    if text.for_scripts > 20_000.max(text.text.len() + text.rest.len()) {
        warnings.push(crate::prompts::errors::web_script_data_warning(
            text.for_scripts / 1000,
        ));
    }
    let replaced_chars = text.text.matches(char::REPLACEMENT_CHARACTER).count();
    if replaced_chars > 0 {
        warnings.push(crate::prompts::errors::web_encoding_warning(replaced_chars));
    }
    set_optional(
        "warnings",
        Some(warnings.join("; ")).filter(|w| !w.is_empty()),
    );
    content["lines"] = json!(text.text.lines().count());
    // The file contains each link target once, and the text outside the main part, at the end.
    let mut labels = std::mem::take(&mut text.labels);
    labels.sort();
    labels.dedup_by_key(|l| l.0);
    let non_main = std::mem::take(&mut text.rest);
    if !non_main.is_empty() {
        content["non_main_content"] = json!(crate::prompts::errors::web_non_main_notice(number));
        text.text
            .push_str(crate::prompts::errors::WEB_NON_MAIN_HEADER);
        text.text.push_str(&non_main);
    }
    if !labels.is_empty() {
        content["links"] = json!(crate::prompts::errors::web_links_notice(
            labels.len(),
            number,
        ));
        text.text.push_str(crate::prompts::errors::WEB_LINKS_HEADER);
        let line = |(n, label): &(usize, String)| {
            let label: String = label.chars().take(200).collect();
            format!("{open_mark}{n}{close_mark} {} {label}", links.of(*n))
                .trim_end()
                .to_string()
        };
        text.text
            .push_str(&labels.iter().map(line).collect::<Vec<_>>().join("\n"));
    }
    (
        said(true, None, content),
        Some(record(text, links.new, &got)),
    )
}

/// The page as text, its links, the relevant excerpts and its headings.
type AsRead = (page::Text, Links, String, String);

/// Convert a page, and select the excerpts and headings to show.
fn read_it(
    got: &FetchedPage,
    from: Address,
    known: Vec<String>,
    wanted: &str,
) -> Result<AsRead, String> {
    let mut links = Links::new(from, known);
    let text = as_text(got, &mut links)?;
    let (shown, headings) = (
        page::passages(&text.text, wanted, MAX_EXCERPT_BYTES),
        page::outline(&text.text),
    );
    Ok((text, links, shown, headings))
}

/// The most recent task of this subagent.
fn task(t: &Thread) -> &str {
    let last = t.records.iter().rev().find_map(|r| match r {
        Record::Say { text, .. } => Some(text.as_str()),
        _ => None,
    });
    last.unwrap_or("")
}

/// The characters that browsers use for 0x80 to 0x9F, regardless of the declared Western encoding.
/// Without them, a dash between two numbers would be lost, for example.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// Convert a page to text. This uses only the stored bytes and content type, and has no network
/// access.
fn as_text(got: &FetchedPage, links: &mut Links) -> Result<page::Text, String> {
    let kind = got.kind.split(';').next().unwrap_or("").trim();
    let begins =
        String::from_utf8_lossy(&got.body[..got.body.len().min(2048)]).to_ascii_lowercase();
    let is_html = match kind {
        "" => begins.contains("<html") || begins.contains("<!doctype html"),
        _ => kind == "text/html" || kind == "application/xhtml+xml",
    };
    let names = [
        "json",
        "xml",
        "yaml",
        "toml",
        "javascript",
        "x-sh",
        "sql",
        "x-ndjson",
    ];
    let of_text = kind.is_empty()
        || kind.starts_with("text/")
        || kind.strip_prefix("application/").is_some_and(|k| {
            names
                .iter()
                .any(|n| k == *n || k.ends_with(&format!("+{n}")))
        });
    if !of_text && !is_html || got.body.contains(&0) && !is_html {
        return Err(if of_text {
            crate::prompts::errors::WEB_BINARY_CONTENT.to_string()
        } else {
            crate::prompts::errors::web_unsupported_content_type(kind)
        });
    }
    let said = |s: &str| {
        s.split("charset=")
            .nth(1)
            .map(|c| c.trim_start_matches(['"', '\'']).to_string())
    };
    let charset = said(&got.kind)
        .or_else(|| said(&begins).filter(|_| is_html))
        .unwrap_or_default();
    let western = ["iso-8859-1", "windows-1252", "latin1", "iso-8859-15"]
        .iter()
        .any(|w| charset.starts_with(w));
    let words = match std::str::from_utf8(&got.body) {
        Err(_) if western => {
            let one = |b: &u8| match b {
                0x80..=0x9f => WINDOWS[usize::from(b - 0x80)],
                0xa4 if charset.starts_with("iso-8859-15") => '€',
                b => *b as char,
            };
            got.body.iter().map(one).collect()
        }
        _ => String::from_utf8_lossy(&got.body),
    };
    Ok(if is_html {
        page::html(&words, links)
    } else {
        page::other(&words, links)
    })
}

/// The time in UTC, to the minute, with the zone.
pub(crate) fn utc(unix_ms: u64) -> String {
    let mut time: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::gmtime_r(&((unix_ms / 1000) as _), &mut time) };
    format!(
        "{}-{:02}-{:02} {:02}:{:02} UTC",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday,
        time.tm_hour,
        time.tm_min
    )
}

// ---- page files, for commands and for the lead ----

/// Write a page to the directory in which the subagent's commands can read it.
pub(crate) fn write_page(folder: &Path, page: &Record) -> Result<(), String> {
    match page {
        Record::Page { number, text, .. } if !text.is_empty() => {
            fs::write(folder.join(format!("{number}.txt")), format!("{text}\n"))
                .map_err(|e| format!("keep a page: {e}"))
        }
        Record::Search { number, text, .. } => {
            fs::write(folder.join(format!("s{number}.txt")), format!("{text}\n"))
                .map_err(|e| format!("keep what a search brought: {e}"))
        }
        _ => Ok(()),
    }
}

/// The title and text of a page or a search result by the file name that the subagent uses
/// (`7.txt`, `s2.txt`). The line numbers are those the subagent saw.
pub fn shown<'a>(file: &str, records: &'a [Record]) -> Option<([String; 2], &'a str)> {
    records.iter().rev().find_map(|r| match r {
        Record::Page {
            number,
            way,
            read_at,
            text,
            title,
            ..
        } if !text.is_empty() && file == format!("{number}.txt") => {
            let title = title
                .as_deref()
                .map_or(String::new(), |t| format!("{t} · "));
            Some((
                [
                    way.last()?.clone(),
                    format!("{title}as it was {}", utc(*read_at)),
                ],
                text.as_str(),
            ))
        }
        Record::Search {
            number,
            by,
            queries,
            asked_at,
            text,
            ..
        } if file == format!("s{number}.txt") => Some((
            [
                queries.join(" · "),
                format!(
                    "what {by} showed of pages, none of them opened, {}",
                    utc(*asked_at)
                ),
            ],
            text.as_str(),
        )),
        _ => None,
    })
}

/// A reference in the answer of a subagent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cited {
    /// The file name used in the answer, such as `7.txt`, if the subagent had that file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The address of the page. Not set for a search result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Why the reference is incorrect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrong: Option<String>,
}

/// Parse a line written by `sources`. These lines are read by a model and stored in journals, so
/// this is the only place that parses them, and it must accept those of all earlier versions.
pub fn cited(line: &str) -> Cited {
    match line.split_once(" is ") {
        Some((file, rest)) if file.ends_with(".txt") => {
            let address = rest
                .split_once(", read ")
                .map(|r| r.0.to_string())
                .filter(|a| !a.is_empty());
            Cited {
                file: Some(file.into()),
                address,
                wrong: None,
            }
        }
        _ => Cited {
            file: None,
            address: None,
            wrong: Some(line.into()),
        },
    }
}

/// The sources for references such as `7.txt` or `7.txt:120` in an answer, for readers who do not
/// have these files: the address, when the page was read, and any reference that is incorrect.
pub fn sources(answer: &str, records: &[Record]) -> Vec<String> {
    let mut line_counts = HashMap::new();
    let mut out: Vec<String> = Vec::new();
    for (at, _) in answer.match_indices(".txt") {
        let before = &answer[..at];
        let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let Ok(number) = before[before.len() - digits..].parse::<u64>() else {
            continue;
        };
        // A search result is not the page itself, and the reader of the answer has to be able to
        // tell the difference.
        let ahead = &before[..before.len() - digits];
        let searched =
            ahead.ends_with('s') && !ahead[..ahead.len() - 1].ends_with(char::is_alphanumeric);
        if searched {
            let by = records.iter().find_map(|r| match r {
                Record::Search {
                    number: n,
                    by,
                    asked_at,
                    ..
                } if *n == number => Some(format!(
                    "what {by} showed of pages, asked {}; no page that was opened",
                    utc(*asked_at)
                )),
                _ => None,
            });
            let said = by.map_or(format!("s{number}.txt: it made no such search"), |b| {
                format!("s{number}.txt is {b}")
            });
            if !out.contains(&said) {
                out.push(said);
            }
            continue;
        }
        let page = records.iter().rev().find_map(|r| match r {
            Record::Page {
                number: n,
                way,
                read_at,
                text,
                ..
            } if *n == number && !text.is_empty() => Some((way, read_at, text)),
            _ => None,
        });
        let line = answer[at + 4..].strip_prefix(':').unwrap_or("");
        let line = line[..line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len()]
            .parse::<usize>();
        let said = match (page, line) {
            (None, _) => format!("{number}.txt: it opened no such page"),
            (Some((_, _, text)), Ok(line))
                if line == 0
                    || line
                        > *line_counts
                            .entry(number)
                            .or_insert_with(|| text.lines().count()) =>
            {
                format!("{number}.txt:{line}: that page has no such line")
            }
            (Some((way, at, _)), _) => {
                format!(
                    "{number}.txt is {}, read {}",
                    way.last().map_or("", String::as_str),
                    utc(*at)
                )
            }
        };
        if !out.contains(&said) {
            out.push(said);
        }
    }
    out
}

#[cfg(test)]
mod tests;
