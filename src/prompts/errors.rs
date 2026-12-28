//! Model-facing tool error messages, privacy-source labels, and tool-result notices.
//!
//! All stable machine-readable error prefixes (`not_run:`, `not_sent:`, `stopped_by_owner:`,
//! `timed_out:`, `killed_by_signal:`, `still_running:`, `invalid_tool_arguments:`,
//! `tool_call_limit_exceeded:`, `wall_time_exceeded:`, `unsupported_tool_requested:`,
//! `exec_failed:`, `no_answer:`) are preserved here so callers and event parsers stay aligned.

// ---- Privacy source labels (words.rs) ----

pub(crate) const PRIVATE_NON_USER_INPUT: &str = "piped input, an attached image, or non-user text";
pub(crate) const PRIVATE_UNDONE_CHANGES: &str = "previous file changes";
pub(crate) const PRIVATE_LOCAL_DATA: &str =
    "local files, command output, or file-reading subagent responses";

// ---- Engine tool-loop & exec errors (engine.rs) ----

pub(crate) const TOOL_REFUSED_ANSWER_NOW: &str =
    "not_run: turn has reached its final answer step; no further tool calls are allowed";
pub(crate) const TOOL_REFUSED_TIME_FOR_ANSWER: &str =
    "not_run: remaining turn time is reserved for the final answer";
pub(crate) const EXEC_TIMED_OUT: &str = "timed_out: command exceeded its time limit";
pub(crate) const EXEC_STOPPED: &str = "stopped_by_owner: you stopped it";
pub(crate) const EXEC_STOPPED_BEFORE_RUN: &str =
    "stopped_by_owner: you stopped it before execution";
pub(crate) const LEAD_TERMINATED: &str = "its lead is no longer running";

pub(crate) fn tool_call_limit_exceeded(limit_description: &str) -> String {
    format!(
        "tool_call_limit_exceeded: command not run; this role allows at most {limit_description} per turn (max_tool_calls)"
    )
}

pub(crate) fn wall_time_exceeded_no_answer(limit_description: &str) -> String {
    format!(
        "wall_time_exceeded: insufficient time remaining in the {limit_description} turn limit (max_wall_seconds) to obtain a final answer"
    )
}

// ---- Subagent delegation errors (subagents.rs) ----

pub(crate) const SUBAGENT_NO_OUTPUT: &str = "subagent exited without output";
pub(crate) const SUBAGENT_WRITABLE_MUST_BE_ALONE: &str =
    "a writable subagent (\"changes\": true) must be dispatched alone";
pub(crate) const SUBAGENT_ROLE_READ_ONLY: &str =
    "this role is read-only, so subagents cannot modify files";
pub(crate) const SUBAGENT_WEB_DISABLED: &str =
    "this role does not allow web access (\"web\": true in role config)";
pub(crate) const SUBAGENT_SEARCH_DISABLED: &str =
    "this role does not allow web search (\"search\" in role config)";
pub(crate) const SUBAGENT_ONLINE_CANNOT_WRITE: &str =
    "web and search subagents have no file access and cannot set \"changes\": true";
pub(crate) const SUBAGENT_TIME_EXHAUSTED: &str =
    "insufficient time remaining in this turn to start subagents; continue without them";
pub(crate) const SUBAGENT_NO_USER_URLS: &str =
    "no URLs are available to open; ask the user for an https:// URL";
pub(crate) const SUBAGENT_NO_USER_MESSAGE: &str = "no user message is available to quote";
pub(crate) const SUBAGENT_NO_PIPED_TO_ONLINE: &str =
    "piped input cannot be passed to a web or search subagent";

pub(crate) fn subagent_count_out_of_range(max_subagents: usize) -> String {
    format!("specify between 1 and {max_subagents} subagents")
}

pub(crate) fn subagent_missing_search_flag(name: &str) -> String {
    format!("specify whether subagent {name:?} may search: set \"search\": true or false")
}

pub(crate) fn subagent_url_without_web_flag(name: &str) -> String {
    format!(
        "task for subagent {name:?} contains a URL, but \"web\": true is not set; set \"web\": true \
         to fetch it, or \"web\": false to search local files for that URL"
    )
}

pub(crate) fn subagent_no_files_needs_online_flag(name: &str, allowed_flags: &str) -> String {
    format!("role has no file access, so subagent {name:?} must enable {allowed_flags}")
}

pub(crate) fn subagent_role_max_requests_too_low(
    limit_description: &str,
    min_requests: u32,
) -> String {
    format!(
        "this role allows {limit_description} per turn (max_requests), but a subagent requires at least {min_requests}"
    )
}

pub(crate) fn subagent_request_limit_reached(max_subagent_requests: u32) -> String {
    format!(
        "subagent request limit reached ({max_subagent_requests} requests per turn, max_subagent_requests); continue without subagents"
    )
}

pub(crate) fn subagent_search_limit_insufficient(
    remaining: u32,
    max_description: &str,
    requested_subagents: u32,
) -> String {
    let verb = if remaining == 1 { "remains" } else { "remain" };
    format!(
        "only {remaining} of {max_description} {verb} for this turn (max_searches), which is insufficient \
         for {requested_subagents} searching subagents; dispatch fewer or continue without searching"
    )
}

pub(crate) fn subagent_reserved_name(reserved: &str) -> String {
    format!("subagent name {reserved:?} is reserved for the user's message")
}

pub(crate) fn subagent_duplicate_name(name: &str) -> String {
    format!("duplicate subagent name {name:?}")
}

pub(crate) fn subagent_empty_task(name: &str) -> String {
    format!("subagent {name:?} has an empty task")
}

pub(crate) fn subagent_search_requires_user_quote(name: &str, private_source: &str) -> String {
    format!(
        "cannot send a model-authored search task to {name:?} because this thread has seen \
         {private_source}: the task must be an exact, contiguous quotation from the user's message, \
         and \"give\" may only include \"user\". Otherwise, tell the user what to search for."
    )
}

pub(crate) fn subagent_private_terms_rejected(name: &str, terms: &str) -> String {
    format!(
        "subagent {name:?} name or task contains terms found only in private local material: \
         {terms}. Remove those terms or ask the user to include them explicitly."
    )
}

pub(crate) fn subagent_cannot_continue(name: &str) -> String {
    format!("subagent {name:?} has no recorded terms and cannot continue")
}

pub(crate) fn subagent_model_mismatch(name: &str, route: &str) -> String {
    format!(
        "subagent {name:?} uses route {route}; use a new subagent name to select a different model"
    )
}

pub(crate) fn subagent_mode_mismatch(name: &str, web: bool, search: bool) -> String {
    let mode = match (web, search) {
        (true, true) => "web and search (no file access)",
        (true, false) => "web only (no file access)",
        (false, true) => "search only (no file access)",
        (false, false) => "local files (no web access)",
    };
    format!(
        "subagent {name:?} is configured for {mode}; use a new subagent name for different access"
    )
}

pub(crate) fn subagent_search_service_changed(name: &str, previous: &str, current: &str) -> String {
    format!(
        "subagent {name:?} previously searched with {previous}, not {current}; use a new subagent name"
    )
}

pub(crate) fn subagent_write_access_mismatch(name: &str, requested_changes: bool) -> String {
    let current = if requested_changes {
        "read-only"
    } else {
        "writable"
    };
    format!("subagent {name:?} is {current}; use a new subagent name to change write access")
}

pub(crate) fn subagent_route_disallowed(name: &str, route: &str) -> String {
    format!(
        "subagent {name:?} uses route {route}, which is no longer allowed for subagents; use a new subagent name"
    )
}

pub(crate) fn subagent_unknown_route(route: &str, allowed: &str) -> String {
    format!("route {route:?} is not available for subagents; available routes: {allowed}")
}

pub(crate) fn subagent_not_found(name: &str) -> String {
    format!("subagent {name:?} does not exist yet")
}

pub(crate) fn subagent_file_answer_to_online(name: &str) -> String {
    format!(
        "subagent {name:?} had local file access, so its answer cannot be passed to a web or search subagent"
    )
}

pub(crate) fn subagent_no_completed_answer(name: &str) -> String {
    format!("subagent {name:?} did not produce a completed answer")
}

pub(crate) fn subagent_role_selection_disabled() -> String {
    "role_selection_disabled: automatic specialist role selection is disabled for this role".into()
}

pub(crate) fn subagent_role_not_allowed(role: &str, allowed: &str) -> String {
    if allowed.is_empty() {
        format!("role_not_allowed: role {role:?} is not allowed for delegation by this role")
    } else {
        format!(
            "role_not_allowed: role {role:?} is not allowed for delegation; allowed specialist roles: {allowed}"
        )
    }
}

pub(crate) fn subagent_project_role_not_opted_in(role: &str) -> String {
    format!(
        "project_role_not_opted_in: project role {role:?} requires explicit user opt-in in allow_project_roles"
    )
}

pub(crate) fn subagent_role_mismatch(name: &str, existing_role: &str) -> String {
    format!(
        "subagent {name:?} uses role {existing_role:?}; existing threads retain their role, so use a new subagent name"
    )
}

pub(crate) fn subagent_specialist_read_only(role: &str) -> String {
    format!("specialist role {role:?} is read-only and cannot modify files")
}

pub(crate) fn subagent_specialist_no_files(role: &str) -> String {
    format!("specialist role {role:?} has no file access")
}

pub(crate) fn subagent_specialist_web_disabled(role: &str) -> String {
    format!("specialist role {role:?} does not allow web access")
}

pub(crate) fn subagent_specialist_search_mismatch(role: &str) -> String {
    format!("specialist role {role:?} does not authorize this search service")
}

pub(crate) fn subagent_specialist_no_common_route(role: &str) -> String {
    format!("specialist role {role:?} shares no allowed subagent routes with the lead")
}

pub(crate) fn subagent_specialist_route_disallowed(
    role: &str,
    route: &str,
    allowed: &str,
) -> String {
    format!(
        "route {route:?} is not permitted by both the lead and specialist role {role:?}; eligible routes: {allowed}"
    )
}

// ---- Web retrieval errors & notices (web.rs) ----

pub(crate) const WEB_URL_SCHEME_UNSUPPORTED: &str = "only http:// and https:// URLs are supported";
pub(crate) const WEB_URL_USERINFO_DISALLOWED: &str =
    "URLs with embedded userinfo (@) are not allowed";
pub(crate) const WEB_URL_NON_DEFAULT_PORT: &str = "non-default ports are not allowed";
pub(crate) const WEB_URL_NON_ASCII_HOST: &str =
    "hostname must use plain ASCII labels (IDN/punycode is not allowed)";
pub(crate) const WEB_URL_NON_PUBLIC_HOST: &str =
    "hostname must be a public domain name, not an IP address or local network name";
pub(crate) const WEB_LOCK_TIMED_OUT: &str = "wait timed out before lock was acquired";
pub(crate) const WEB_INVALID_REDIRECT_TARGET: &str = "redirect target is not a valid public URL";
pub(crate) const WEB_CROSS_SITE_REDIRECT_BLOCKED: &str =
    "redirect points to another site that cannot be opened";
pub(crate) const WEB_BINARY_CONTENT: &str = "response contains binary data rather than text";
pub(crate) const WEB_SCRIPT_RENDERED_WARNING: &str =
    "extracted text is very short relative to HTML size; page may require JavaScript";
pub(crate) const WEB_NON_MAIN_HEADER: &str = "\n\nNon-main page sections:\n";
pub(crate) const WEB_LINKS_HEADER: &str = "\n\nLinks:\n";

pub(crate) fn web_url_too_long_or_invalid(max_bytes: usize) -> String {
    format!(
        "URL exceeds {max_bytes} bytes or contains whitespace, backslashes, or control characters"
    )
}

pub(crate) fn web_dns_failed(site: &str, error: &std::io::Error) -> String {
    format!("{site} could not be resolved: {error}")
}

pub(crate) fn web_dns_empty(site: &str) -> String {
    format!("{site} resolved to no addresses")
}

pub(crate) fn web_non_public_ip(site: &str, ip: std::net::IpAddr) -> String {
    format!("not opened: {site} resolved to non-public IP address {ip}")
}

pub(crate) fn web_transport_error(site: &str, kind: impl std::fmt::Display) -> String {
    format!("{site} failed to respond: {kind}")
}

pub(crate) fn web_compressed_response(site: &str) -> String {
    format!("{site} returned compressed Content-Encoding, which is not supported")
}

pub(crate) fn web_connection_closed(site: &str, error: impl std::fmt::Display) -> String {
    format!("{site} closed the connection unexpectedly: {error}")
}

pub(crate) fn web_response_too_large(site: &str, max_bytes: usize) -> String {
    format!("{site} response exceeded {max_bytes} bytes")
}

pub(crate) fn web_redirect_limit_exceeded(max_redirects: usize) -> String {
    format!("exceeded maximum redirect limit ({max_redirects})")
}

pub(crate) fn web_host_repeated_timeouts(site: &str) -> String {
    format!("{site} timed out twice consecutively; pausing requests to this host")
}

pub(crate) fn web_host_rate_limited(site: &str, status: u16) -> String {
    format!("{site} rate-limited requests (HTTP {status})")
}

pub(crate) fn web_host_backoff(reason: &str, remaining_seconds: &str) -> String {
    format!("{reason} for {remaining_seconds}; try other pages")
}

pub(crate) fn web_invalid_link_number(number: usize, max_number: usize) -> String {
    format!("invalid link number {number}: valid range is 1 to {max_number}")
}

pub(crate) fn web_slot_timeout(site: &str) -> String {
    format!("{site} timed out while waiting for a shared request slot; try other pages")
}

pub(crate) fn web_cross_site_redirect_notice(
    open_mark: char,
    number: usize,
    close_mark: char,
    target: &str,
) -> String {
    format!(
        "Not fetched: this URL redirects to another site, {open_mark}{number}{close_mark} {target}\n\
         Call open with number {number} to retrieve it."
    )
}

pub(crate) fn web_truncated_notice(max_bytes: u64) -> String {
    format!("response truncated after {max_bytes} bytes")
}

pub(crate) fn web_script_data_warning(kilobytes: usize) -> String {
    format!("page embeds {kilobytes} kB of script data; lists or discussions may be incomplete")
}

pub(crate) fn web_encoding_warning(replaced_chars: usize) -> String {
    let subject = if replaced_chars == 1 {
        "character was"
    } else {
        "characters were"
    };
    format!("{replaced_chars} undecodable {subject} replaced due to an unsupported text encoding")
}

pub(crate) fn web_non_main_notice(page_number: usize) -> String {
    format!("navigation and non-main page sections are appended at the end of {page_number}.txt")
}

pub(crate) fn web_links_notice(link_count: usize, page_number: usize) -> String {
    let noun = if link_count == 1 { "link" } else { "links" };
    format!("{link_count} {noun} listed at the end of {page_number}.txt")
}

pub(crate) fn web_unsupported_content_type(content_type: &str) -> String {
    let label = if content_type.is_empty() {
        "unknown"
    } else {
        content_type
    };
    format!("unsupported content type: {label}")
}

// ---- Search errors & notices (search/mod.rs, search/parallel.rs) ----

pub(crate) const SEARCH_NO_OUTPUT: &str = "search exited without output";
pub(crate) const SEARCH_SENT_OUTCOME_UNKNOWN: &str =
    "query was already sent and its outcome is unknown";
pub(crate) const SEARCH_LIMIT_EXHAUSTED: &str =
    "nothing was sent: search limit for this turn is exhausted; continue with existing results";
pub(crate) const SEARCH_CACHED_IN_TURN: &str =
    "duplicate search already executed in this turn; returning cached results from the earlier subagent";
pub(crate) const SEARCH_EMPTY_RESULTS: &str =
    "No results found. Try different or fewer search terms.";

pub(crate) fn search_query_count_error(max_variants: usize) -> String {
    format!("provide between 1 and {max_variants} queries")
}

pub(crate) fn search_query_length_error(max_query_chars: usize, max_goal_chars: usize) -> String {
    format!(
        "each query must be 1 to {max_query_chars} characters, and the goal at most {max_goal_chars} characters"
    )
}

pub(crate) fn search_permanent_error(reason: &str) -> String {
    format!("{reason}; continue without searching")
}

pub(crate) fn search_duplicate_blocked(reason: &str) -> String {
    format!("{reason}; duplicate queries are blocked for the rest of this turn, so use different search terms")
}

pub(crate) fn search_temporary_backoff(reason: &str, remaining_seconds: &str) -> String {
    format!("{reason}; retry blocked for {remaining_seconds}")
}

pub(crate) fn search_http_error(service_name: &str, status: u16, detail: &str) -> String {
    format!("{service_name} returned HTTP {status}{detail}")
}

pub(crate) fn search_invalid_json(line: usize, column: usize) -> String {
    format!("invalid JSON response at line {line}, column {column}")
}

pub(crate) fn search_omitted_pages_notice(page_count: &str) -> String {
    format!("{page_count} omitted because their URLs are not permitted")
}

pub(crate) fn search_result_published_date(date: &str) -> String {
    format!("published {date} (reported by search service)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_messages_preserve_machine_readable_prefixes_and_grammar() {
        assert!(TOOL_REFUSED_ANSWER_NOW.starts_with("not_run: "));
        assert!(TOOL_REFUSED_TIME_FOR_ANSWER.starts_with("not_run: "));
        assert!(EXEC_TIMED_OUT.starts_with("timed_out: "));
        assert!(EXEC_STOPPED.starts_with("stopped_by_owner: "));
        assert!(EXEC_STOPPED_BEFORE_RUN.starts_with("stopped_by_owner: "));
        assert!(tool_call_limit_exceeded("5 commands").starts_with("tool_call_limit_exceeded: "));
        assert!(wall_time_exceeded_no_answer("60 seconds").starts_with("wall_time_exceeded: "));

        assert!(subagent_search_limit_insufficient(1, "1 search", 2)
            .starts_with("only 1 of 1 search remains for this turn (max_searches)"));
        assert!(subagent_search_limit_insufficient(2, "4 searches", 3)
            .starts_with("only 2 of 4 searches remain for this turn (max_searches)"));
        assert!(web_encoding_warning(1).starts_with("1 undecodable character was replaced"));
        assert!(web_encoding_warning(2).starts_with("2 undecodable characters were replaced"));
        assert_eq!(web_links_notice(1, 3), "1 link listed at the end of 3.txt");
        assert_eq!(web_links_notice(4, 3), "4 links listed at the end of 3.txt");
    }
}
