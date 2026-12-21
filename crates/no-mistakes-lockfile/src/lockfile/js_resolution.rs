use super::ResolutionKind;

const BARE_PROTOCOL_PREFIXES: &[&str] = &[
    "http://",
    "https://",
    "git+",
    "git://",
    "ssh://",
    "file:",
    "github:",
    "gitlab:",
    "bitbucket:",
    "workspace:",
    "link:",
    "portal:",
    "root:",
];

pub(super) fn is_bare_protocol(specifier: &str) -> bool {
    let lower = specifier.to_ascii_lowercase();
    BARE_PROTOCOL_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

pub(super) fn split_package_specifier(specifier: &str) -> Option<(&str, &str)> {
    if is_bare_protocol(specifier) {
        return None;
    }
    if let Some(rest) = specifier.strip_prefix('@') {
        let pos = rest.find('@')?;
        Some((&specifier[..=pos], &rest[pos + 1..]))
    } else {
        specifier.split_once('@')
    }
}

const MAX_REFERENCE_NESTING: usize = 8;

pub(super) fn classify_reference(reference: &str, strict: bool) -> Option<ResolutionKind> {
    classify_nested(reference, MAX_REFERENCE_NESTING)
        .or_else(|| (!strict).then_some(ResolutionKind::Other))
}

fn classify_nested(reference: &str, remaining: usize) -> Option<ResolutionKind> {
    let trimmed = reference.trim();
    if let Some(rest) = strip_prefix_ignore_case(trimmed, "virtual:") {
        let inner = rest.split_once('#').map_or(rest, |(_, inner)| inner);
        return classify_nested(inner, remaining.checked_sub(1)?);
    }
    if let Some(rest) = strip_prefix_ignore_case(trimmed, "patch:") {
        let remaining = remaining.checked_sub(1)?;
        let before_fragment = rest.split_once('#').map_or(rest, |(head, _)| head);
        let inner = split_package_specifier(before_fragment)
            .map_or(before_fragment, |(_, ref_part)| ref_part);
        let decoded = decode_scheme_colon(inner);
        return classify_nested(&decoded, remaining);
    }
    Some(classify_leaf(trimmed))
}

fn classify_leaf(trimmed: &str) -> ResolutionKind {
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("workspace:") || lower.starts_with("root:") {
        return ResolutionKind::Workspace;
    }
    if lower.starts_with("npm:") {
        return ResolutionKind::Registry;
    }
    if lower.starts_with("portal:") || lower.starts_with("link:") {
        return ResolutionKind::Directory;
    }
    if let Some(path) = strip_prefix_ignore_case(trimmed, "file:") {
        return if is_tarball_path(path) {
            ResolutionKind::Tarball
        } else {
            ResolutionKind::Directory
        };
    }
    if lower.starts_with("git:")
        || lower.starts_with("git+http://")
        || lower.starts_with("git+https://")
        || lower.starts_with("git+ssh://")
        || lower.starts_with("git+file://")
        || lower.starts_with("ssh://")
        || lower.starts_with("github:")
        || lower.starts_with("gitlab:")
        || lower.starts_with("bitbucket:")
    {
        return ResolutionKind::Git;
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return classify_http_url(trimmed);
    }
    if has_scheme_prefix(trimmed) {
        return ResolutionKind::Other;
    }
    ResolutionKind::Registry
}

pub(super) fn classify_classic(
    header: &str,
    resolved: &str,
    strict: bool,
) -> Option<ResolutionKind> {
    let first = header
        .split_once(", ")
        .map_or(header, |(first, _)| first)
        .trim_matches('"');
    if is_bare_protocol(first) {
        return classify_reference(first, strict);
    }
    if let Some((_, reference)) = split_package_specifier(first) {
        if has_scheme_prefix(reference) {
            return classify_reference(reference, strict);
        }
    }
    let lower = resolved.to_ascii_lowercase();
    if lower.starts_with("git+")
        || lower.starts_with("git://")
        || lower.starts_with("ssh://")
        || ((lower.starts_with("http://") || lower.starts_with("https://"))
            && is_git_path(resolved))
    {
        return Some(ResolutionKind::Git);
    }
    Some(ResolutionKind::Registry)
}

fn classify_http_url(url: &str) -> ResolutionKind {
    if is_tarball_path(url) {
        return ResolutionKind::Tarball;
    }
    let fragment = url
        .split_once('#')
        .map(|(_, f)| f.to_ascii_lowercase())
        .unwrap_or_default();
    if is_git_path(url)
        || fragment.contains("commit=")
        || fragment.contains("head=")
        || fragment.contains("tag=")
        || fragment.contains("branch=")
    {
        return ResolutionKind::Git;
    }
    ResolutionKind::Tarball
}

fn url_path(raw: &str) -> &str {
    raw.split_once(['?', '#']).map_or(raw, |(path, _)| path)
}

pub(super) fn is_tarball_path(raw: &str) -> bool {
    let path = url_path(raw).to_ascii_lowercase();
    path.ends_with(".tgz") || path.ends_with(".tar.gz") || path.ends_with(".tar")
}

fn is_git_path(raw: &str) -> bool {
    url_path(raw).to_ascii_lowercase().ends_with(".git")
}

pub(super) fn has_scheme_prefix(value: &str) -> bool {
    let Some((scheme, _)) = value.split_once(':') else {
        return false;
    };
    !scheme.is_empty()
        && scheme
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

pub(super) fn strip_prefix_ignore_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let head = value.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &value[prefix.len()..])
}

fn decode_scheme_colon(value: &str) -> String {
    if let Some((scheme, rest)) = value.split_once("%3A").or_else(|| value.split_once("%3a")) {
        format!("{scheme}:{rest}")
    } else {
        value.to_string()
    }
}
