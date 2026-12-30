#[doc(hidden)]
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NativeRouteFact {
    pub method: String,
    pub path: String,
    pub handler: String,
    pub line: usize,
    pub implicit_head: bool,
}

impl NativeRouteFact {
    // Django path entries have a handler lookup. Python decorators do not.
    // Keep the case-insensitive Flask converter internal to matching.
    pub(crate) fn matching_path<'a>(
        &'a self,
        handlers: &[(String, String)],
    ) -> std::borrow::Cow<'a, str> {
        if self.path.contains("<uuid:")
            && !handlers
                .iter()
                .any(|(path, handler)| path == &self.path && handler == &self.handler)
        {
            return self.path.replace("<uuid:", "<uuid-ci:").into();
        }
        self.path.as_str().into()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NativeHttpCallFact {
    pub method: String,
    pub path: String,
    pub line: usize,
}

pub(crate) fn methods_compatible(
    call_method: &str,
    route_method: &str,
    implicit_head: bool,
) -> bool {
    let call = call_method.trim();
    let route = route_method.trim();
    call.is_empty()
        || route.is_empty()
        || call == "*"
        || route == "*"
        || route.eq_ignore_ascii_case("ALL")
        || call.eq_ignore_ascii_case("ALL")
        || call.eq_ignore_ascii_case(route)
        || (implicit_head && call.eq_ignore_ascii_case("HEAD") && route.eq_ignore_ascii_case("GET"))
}

pub(crate) fn normalize_http_method(raw: &str) -> String {
    match raw.trim().to_ascii_uppercase().as_str() {
        "GET" => "GET".to_string(),
        "POST" => "POST".to_string(),
        "PUT" => "PUT".to_string(),
        "PATCH" => "PATCH".to_string(),
        "DELETE" => "DELETE".to_string(),
        "HEAD" => "HEAD".to_string(),
        "OPTIONS" => "OPTIONS".to_string(),
        "TRACE" => "TRACE".to_string(),
        "CONNECT" => "CONNECT".to_string(),
        "ANY" | "ALL" | "*" => "*".to_string(),
        _ => "*".to_string(),
    }
}

pub(crate) fn normalize_route_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "/".to_string();
    }
    if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

pub(crate) fn join_route_prefix(prefix: &str, suffix: &str) -> String {
    let p = prefix.trim().trim_matches('/');
    let s = suffix.trim().trim_matches('/');
    match (p.is_empty(), s.is_empty()) {
        (true, true) => "/".to_string(),
        (true, false) => format!("/{s}"),
        (false, true) => format!("/{p}"),
        (false, false) => format!("/{p}/{s}"),
    }
}

pub(crate) fn route_pairs_from_facts(routes: &[NativeRouteFact]) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = routes
        .iter()
        .map(|route| (route.path.clone(), route.handler.clone()))
        .collect();
    pairs.sort();
    pairs.dedup();
    pairs
}

pub(crate) fn call_paths_from_facts(calls: &[NativeHttpCallFact]) -> Vec<String> {
    let mut paths: Vec<String> = calls.iter().map(|call| call.path.clone()).collect();
    paths.sort();
    paths.dedup();
    paths
}

pub(crate) fn static_client_path(raw: &str, allow_external_host: bool) -> Option<String> {
    if raw.starts_with("//") || raw.contains(['$', '{']) || !valid_percent_encoding(raw) {
        return None;
    }
    if raw.starts_with('/') {
        return Some(super::normalize_route_pattern(raw));
    }
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    if !allow_external_host && !loopback_host(url.host()) {
        return None;
    }
    Some(super::normalize_route_pattern(url.path()))
}

fn valid_percent_encoding(path: &str) -> bool {
    path.as_bytes()
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'%')
        .all(|(index, _)| {
            path.as_bytes()
                .get(index + 1..index + 3)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        })
}

fn loopback_host(host: Option<url::Host<&str>>) -> bool {
    match host {
        Some(url::Host::Domain("localhost")) => true,
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}

pub(crate) fn unquote_any_string(raw: &str) -> Option<&str> {
    if let Some(inner) = raw.strip_prefix("r\"").and_then(|s| s.strip_suffix('"')) {
        return Some(inner);
    }
    if let Some(inner) = raw.strip_prefix("r'").and_then(|s| s.strip_suffix('\'')) {
        return Some(inner);
    }
    if let Some(inner) = raw.strip_prefix("@\"").and_then(|s| s.strip_suffix('"')) {
        return Some(inner);
    }
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('`').and_then(|s| s.strip_suffix('`')))
        .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
}

pub(crate) fn apply_mount_replacements(
    file: &mut super::facts::LangFileFacts,
    replacements: Vec<(NativeRouteFact, Vec<NativeRouteFact>)>,
) {
    if replacements.is_empty() {
        return;
    }
    let raw: std::collections::HashSet<_> = replacements.iter().map(|(route, _)| route).collect();
    file.routes.retain(|route| !raw.contains(route));
    file.routes
        .extend(replacements.into_iter().flat_map(|(_, mounted)| mounted));
    file.routes.sort();
    file.routes.dedup();
    file.route_handlers = route_pairs_from_facts(&file.routes);
}

pub(crate) fn push_route_diagnostics(
    facts: &mut super::facts::LangFactMap,
    gaps: Vec<(std::path::PathBuf, usize, String)>,
) {
    for (file, line, message) in gaps {
        if let Some(entry) = facts.files.get_mut(&file) {
            entry.route_diagnostics.push((line, message));
            entry.route_diagnostics.sort();
            entry.route_diagnostics.dedup();
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "http_evidence_tests.rs"]
mod tests;
