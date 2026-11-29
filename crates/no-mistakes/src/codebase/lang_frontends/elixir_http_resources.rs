use regex::Regex;
use std::sync::OnceLock;

#[path = "elixir_http_scan.rs"]
mod scan;

pub(super) use scan::code_without_comment;

#[derive(Clone, Copy)]
pub(super) struct PendingResources {
    pub indent: usize,
    delim_depth: i32,
}

pub(super) enum PendingStep {
    Continue(PendingResources),
    OpenedBlock(usize),
    ClosedWithoutBlock,
}

pub(super) fn is_block_open(trimmed: &str, code: &str) -> bool {
    is_resources_call(trimmed) && code.split_whitespace().last() == Some("do")
}

pub(super) fn start_multiline(
    trimmed: &str,
    code: &str,
    indent: usize,
) -> Option<PendingResources> {
    if !is_resources_call(trimmed) {
        return None;
    }
    let delim_depth = scan::delim_delta(code);
    (delim_depth > 0 || code.ends_with(',')).then_some(PendingResources {
        indent,
        delim_depth,
    })
}

pub(super) fn advance_multiline(pending: PendingResources, code: &str) -> PendingStep {
    let delim_depth = pending.delim_depth + scan::delim_delta(code);
    if delim_depth > 0 || code.ends_with(',') {
        return PendingStep::Continue(PendingResources {
            indent: pending.indent,
            delim_depth,
        });
    }
    if code.split_whitespace().last() == Some("do") {
        PendingStep::OpenedBlock(pending.indent)
    } else {
        PendingStep::ClosedWithoutBlock
    }
}

fn is_resources_call(trimmed: &str) -> bool {
    trimmed.starts_with("resources ") || trimmed.starts_with("resources(")
}

pub(super) fn parse_resources(trimmed: &str) -> Option<Vec<(String, String)>> {
    let cap = resources_re().captures(trimmed)?;
    let path = cap.get(1)?.as_str();
    if path.contains("#{") {
        return None;
    }
    let controller = cap.get(2)?.as_str();
    Some(expand(path, controller))
}

fn expand(path: &str, controller: &str) -> Vec<(String, String)> {
    let base = path.trim_end_matches('/');
    let member = format!("{base}/:id");
    [
        ("index", base.to_string()),
        ("create", base.to_string()),
        ("new", format!("{base}/new")),
        ("show", member.clone()),
        ("edit", format!("{member}/edit")),
        ("update", member.clone()),
        ("delete", member),
    ]
    .into_iter()
    .map(|(action, path)| (path, format!("{controller}.{action}")))
    .collect()
}

fn resources_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^resources\s+["']([^"']+)["']\s*,\s*([A-Z][A-Za-z0-9_.]*)\s*$"#)
            .expect("phoenix resources")
    })
}

pub(super) fn parse_scope(trimmed: &str) -> Option<(Option<String>, bool)> {
    if !(trimmed.starts_with("scope ") || trimmed.starts_with("scope(")) {
        return None;
    }
    let prefix = phoenix_scope_re().captures(trimmed).and_then(|cap| {
        let path = cap.get(1)?.as_str();
        (!path.contains("#{")).then(|| path.to_string())
    });
    Some((prefix, is_inline_scope(trimmed)))
}

fn is_inline_scope(trimmed: &str) -> bool {
    let code = code_without_comment(trimmed);
    code.contains(", do:")
        || (code.split_whitespace().last() == Some("end")
            && code.split_whitespace().any(|word| word == "do"))
}

pub(super) fn inline_scope_verb(trimmed: &str) -> Option<&str> {
    let code = code_without_comment(trimmed);
    let after = code.split_once(" do ")?.1.trim();
    Some(after.strip_suffix("end")?.trim())
}

pub(super) fn parse_verb(trimmed: &str) -> Option<(String, String)> {
    let cap = phoenix_route_re().captures(trimmed)?;
    Some((
        cap.get(1)?.as_str().to_string(),
        format!("{}.{}", cap.get(2)?.as_str(), cap.get(3)?.as_str()),
    ))
}

fn phoenix_scope_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^scope\s+["']([^"']+)["']\s*(?:,|\s+do\b|$)"#).expect("phoenix scope")
    })
}

fn phoenix_route_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"^(?:get|post|put|patch|delete)\s+["']([^"']+)["']\s*,\s*([A-Z][A-Za-z0-9_.]*)\s*,\s*:([a-z_][A-Za-z0-9_]*)"#,
        )
        .expect("phoenix route")
    })
}
