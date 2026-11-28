use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub(super) struct PendingResources {
    pub indent: usize,
    paren_depth: i32,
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
    let paren_depth = paren_delta(code);
    (paren_depth > 0 || code.ends_with(',')).then_some(PendingResources {
        indent,
        paren_depth,
    })
}

pub(super) fn advance_multiline(pending: PendingResources, code: &str) -> PendingStep {
    let paren_depth = pending.paren_depth + paren_delta(code);
    if paren_depth > 0 || code.ends_with(',') {
        return PendingStep::Continue(PendingResources {
            indent: pending.indent,
            paren_depth,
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

pub(super) fn code_without_comment(trimmed: &str) -> &str {
    let mut in_string = false;
    let mut quote = '\0';
    for (i, ch) in trimmed.char_indices() {
        if in_string {
            if ch == quote {
                in_string = false;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_string = true;
            quote = ch;
        } else if ch == '#' {
            return trimmed[..i].trim_end();
        }
    }
    trimmed
}

fn paren_delta(code: &str) -> i32 {
    let mut delta = 0i32;
    let mut in_string = false;
    let mut quote = '\0';
    let mut escaped = false;
    for ch in code.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == quote {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_string = true;
                quote = ch;
            }
            '(' => delta += 1,
            ')' => delta -= 1,
            _ => {}
        }
    }
    delta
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
