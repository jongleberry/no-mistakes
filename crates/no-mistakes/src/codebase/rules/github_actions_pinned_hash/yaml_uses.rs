use super::{RuleFinding, RULE_ID};
use crate::codebase::yaml_document::{Document, Kind};
use granit_parser::ScalarStyle;
use regex::Regex;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ActionUse {
    pub(super) value: String,
    pub(super) line: usize,
    pub(super) comment_line: usize,
}

pub(super) fn append_uses(
    doc: &Document,
    content: &str,
    file: &str,
    sha_re: &Regex,
    version_re: &Regex,
    findings: &mut Vec<RuleFinding>,
) {
    let source_lines: Vec<&str> = content.lines().collect();
    for action in collect_uses(doc, &source_lines) {
        if exempt(&action.value) {
            continue;
        }
        let comment = doc.comment(action.comment_line).unwrap_or("");
        if let Some(finding) =
            unpinned_finding(file, action.line, &action.value, sha_re, version_re, comment)
        {
            findings.push(finding);
        }
    }
}

pub(super) fn exempt(uses_value: &str) -> bool {
    uses_value.starts_with("./")
        || uses_value.starts_with("../")
        || uses_value.starts_with("docker://")
}

pub(super) fn unpinned_finding(
    file: &str,
    line_num: usize,
    uses_value: &str,
    sha_re: &Regex,
    version_re: &Regex,
    comment: &str,
) -> Option<RuleFinding> {
    let ref_part = uses_value.rsplit_once('@').map_or("", |(_, part)| part);
    let sha_ok = sha_re.is_match(ref_part);
    let comment_ok = version_re.is_match(comment);
    if sha_ok && comment_ok {
        return None;
    }
    let reason = if !sha_ok {
        format!("`{ref_part}` is not a 40-char commit SHA")
    } else {
        format!("trailing comment must be `# v1.2.3` or `# 1.87.0`, got `{comment}`")
    };
    Some(RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: line_num,
        message: format!(
            "{file}:{line_num}: `uses: {uses_value}` — {reason} \
             (pin with `owner/repo@<40-char-sha> # v1.2.3`)"
        ),
        import: None,
        target: None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Jobs,
    Job,
    Steps,
    Step,
}

pub(super) fn collect_uses(doc: &Document, source_lines: &[&str]) -> Vec<ActionUse> {
    let mut out = Vec::new();
    for &root in doc.roots() {
        collect_in(doc, source_lines, root, Place::Root, true, None, &mut out);
    }
    out
}

/// Job `uses` and step `uses` only (plus snippet fixtures with a root sequence or root `uses`).
/// Inputs under `with` or `env` and matrix fields are not action references.
fn collect_in(
    doc: &Document,
    source_lines: &[&str],
    id: usize,
    place: Place,
    at_root: bool,
    inherited_line: Option<usize>,
    out: &mut Vec<ActionUse>,
) {
    let alias_line = inherited_line.or_else(|| doc.is_alias(id).then(|| doc.nodes[id].line));
    match &doc.resolved(id).kind {
        Kind::Mapping(children) => {
            let allow_uses = matches!(place, Place::Job | Place::Step)
                || (at_root && place == Place::Root);
            if allow_uses {
                for pair in children.as_chunks::<2>().0 {
                    if doc.key(pair[0]) == Some("uses") {
                        push_use(doc, source_lines, pair[0], pair[1], alias_line, out);
                    }
                }
            }
            for pair in children.as_chunks::<2>().0 {
                let key = doc.key(pair[0]);
                // `jobs.env` / `jobs.with` are job ids; `with`, `env`, and `<<` are not action containers elsewhere.
                if place != Place::Jobs && matches!(key, Some("with" | "env" | "<<")) {
                    continue;
                }
                let next = if place == Place::Jobs {
                    Place::Job
                } else {
                    match key {
                        Some("jobs") => Place::Jobs,
                        Some("steps") => Place::Steps,
                        _ => Place::Root,
                    }
                };
                collect_in(doc, source_lines, pair[1], next, false, alias_line, out);
            }
        }
        Kind::Sequence(items) => {
            let as_steps = place == Place::Steps || (at_root && place == Place::Root);
            let next = if as_steps { Place::Step } else { place };
            for &item in items {
                collect_in(doc, source_lines, item, next, false, alias_line, out);
            }
        }
        _ => {}
    }
}

fn push_use(
    doc: &Document,
    source_lines: &[&str],
    key_id: usize,
    val_id: usize,
    alias_line: Option<usize>,
    out: &mut Vec<ActionUse>,
) {
    let Some(value) = doc.scalar(val_id).map(str::trim).filter(|v| !v.is_empty()) else {
        return;
    };
    let (line, comment_line) = resolve_lines(doc, source_lines, key_id, val_id, alias_line);
    out.push(ActionUse {
        value: value.to_owned(),
        line,
        comment_line,
    });
}

fn resolve_lines(
    doc: &Document,
    source_lines: &[&str],
    key_id: usize,
    val_id: usize,
    alias_line: Option<usize>,
) -> (usize, usize) {
    if let Some(line) = alias_line.or_else(|| doc.is_alias(val_id).then(|| doc.nodes[val_id].line))
    {
        return (line, line);
    }
    let node = &doc.nodes[val_id];
    if !matches!(node.scalar_style, Some(ScalarStyle::Literal | ScalarStyle::Folded)) {
        return (node.line, node.end_line);
    }
    let key_line = doc.nodes[key_id].line;
    let header_line = (key_line..node.line)
        .rev()
        .find(|&candidate| doc.comment(candidate).is_some())
        .unwrap_or(key_line);
    let last = node.end_line.min(source_lines.len());
    let content_line = (node.line..=last)
        .find(|&line_no| {
            let trimmed = source_lines[line_no - 1].trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
        .unwrap_or(node.line);
    (content_line, header_line)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "yaml_uses_tests.rs"]
mod tests;
