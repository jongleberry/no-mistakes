use crate::lockfile::js_resolution::{
    has_scheme_prefix, is_tarball_path, strip_prefix_ignore_case,
};
use url::Url;

pub(super) fn classify_non_registry_specifier(reference: &str) -> Option<&'static str> {
    let trimmed = reference.trim();
    if let Some(rest) = strip_prefix_ignore_case(trimmed, "virtual:") {
        let inner = rest.split_once('#').map_or(rest, |(_, inner)| inner);
        return classify_non_registry_specifier(inner);
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("patch:") {
        return Some("patch");
    }
    if lower.starts_with("workspace:") || lower.starts_with("root:") || lower.starts_with("npm:") {
        return None;
    }
    if lower.starts_with("portal:") {
        return Some("portal");
    }
    if lower.starts_with("link:") {
        return Some("link");
    }
    if let Some(path) = strip_prefix_ignore_case(trimmed, "file:") {
        return Some(if is_tarball_path(path) {
            "tarball"
        } else {
            "directory"
        });
    }
    if is_git_scheme(&lower) {
        return Some("git");
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return classify_non_registry_http_url(trimmed);
    }
    has_scheme_prefix(trimmed).then_some("other")
}

/// Whether `reference` is an http(s) tarball URL that a package registry serves.
pub fn is_registry_tarball_url(reference: &str) -> bool {
    let trimmed = reference.trim();
    (strip_prefix_ignore_case(trimmed, "https://").is_some()
        || strip_prefix_ignore_case(trimmed, "http://").is_some())
        && classify_non_registry_http_url(trimmed).is_none()
}

fn classify_non_registry_http_url(raw: &str) -> Option<&'static str> {
    let Ok(url) = Url::parse(raw) else {
        return Some("tarball");
    };
    let path = url.path().to_ascii_lowercase();
    let fragment = url.fragment().unwrap_or("").to_ascii_lowercase();
    if path.ends_with(".git")
        || fragment.contains("commit=")
        || fragment.contains("head=")
        || fragment.contains("branch=")
        || fragment.contains("tag=")
    {
        return Some("git");
    }
    if let Some((prefix, tail)) = path.split_once("/-/") {
        if !prefix.is_empty() && is_registry_tarball_tail(tail) {
            return None;
        }
    }
    if url
        .host_str()
        .is_some_and(|h| h.eq_ignore_ascii_case("npm.pkg.github.com"))
        && path.starts_with("/download/")
    {
        return None;
    }
    Some("tarball")
}

fn is_registry_tarball_tail(tail: &str) -> bool {
    let Some(stem) = tail.strip_suffix(".tgz") else {
        return false;
    };
    match stem.split_once('/') {
        None => !stem.is_empty(),
        Some((scope, file)) => {
            let is_scope = scope.strip_prefix('@').is_some_and(|s| !s.is_empty())
                || scope.strip_prefix("%40").is_some_and(|s| !s.is_empty());
            is_scope && !file.is_empty() && !file.contains('/')
        }
    }
}

fn is_git_scheme(lower: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "git:",
        "git+http://",
        "git+https://",
        "git+ssh://",
        "git+file://",
        "ssh://",
        "github:",
        "gitlab:",
        "bitbucket:",
        "gist:",
    ];
    PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}
