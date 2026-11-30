use super::{RuleFinding, RULE_ID};
use crate::codebase::yaml_document::Document;

mod collect;
use collect::collect_uses;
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
    let (actions, incomplete) = collect_uses(doc, &source_lines);
    findings.extend(incomplete.into_iter().map(|line| RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: "cannot verify github-actions-pinned-hash: YAML action traversal exceeded its budget; simplify nested aliases so this check can verify the file".to_string(),
        import: None,
        target: Some("unanalyzable".to_string()),
    }));
    for action in actions {
        if exempt(&action.value) {
            continue;
        }
        let comment = doc.comment(action.comment_line).unwrap_or("");
        if let Some(finding) = unpinned_finding(
            file,
            action.line,
            &action.value,
            sha_re,
            version_re,
            comment,
        ) {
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
    let node = &doc.nodes[val_id];
    if doc.is_alias(val_id) {
        return (alias_line.unwrap_or(node.line), node.line);
    }
    if !matches!(
        node.scalar_style,
        Some(ScalarStyle::Literal | ScalarStyle::Folded)
    ) {
        return (alias_line.unwrap_or(node.line), node.end_line);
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
    (alias_line.unwrap_or(content_line), header_line)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "yaml_uses_tests.rs"]
mod tests;
