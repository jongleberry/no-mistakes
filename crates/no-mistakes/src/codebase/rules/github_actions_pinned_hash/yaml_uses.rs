use super::{RuleFinding, RULE_ID};
use crate::codebase::yaml_document::Document;

mod collect;
use collect::collect_uses_from_root;
use granit_parser::ScalarStyle;
use regex::Regex;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ActionUse<'doc> {
    pub(super) value: &'doc str,
    pub(super) line: usize,
    pub(super) comment_line: usize,
    pub(super) continuation_quote: Option<char>,
}

pub(super) fn append_uses(
    doc: &Document,
    content: &str,
    file: &str,
    sha_re: &Regex,
    version_re: &Regex,
    findings: &mut Vec<RuleFinding>,
) {
    append_uses_slice(doc, 0, false, content, file, sha_re, version_re, findings);
}

pub(super) fn append_uses_from_comment_free(
    doc: &Document,
    start_root: usize,
    content: &str,
    file: &str,
    sha_re: &Regex,
    version_re: &Regex,
    findings: &mut Vec<RuleFinding>,
) {
    append_uses_slice(doc, start_root, true, content, file, sha_re, version_re, findings);
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared action emission helper avoids duplicating budget and pinning checks."
)]
fn append_uses_slice(
    doc: &Document,
    start_root: usize,
    fallback_line_comments: bool,
    content: &str,
    file: &str,
    sha_re: &Regex,
    version_re: &Regex,
    findings: &mut Vec<RuleFinding>,
) {
    let source_lines: Vec<&str> = content.lines().collect();
    let (actions, incomplete) = collect_uses_from_root(doc, start_root, &source_lines);
    findings.extend(incomplete.into_iter().map(|line| RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: "cannot verify github-actions-pinned-hash: YAML action traversal exceeded its budget; simplify nested aliases so this check can verify the file".to_string(),
        import: None,
        target: Some("unanalyzable".to_string()),
    }));
    for action in actions {
        if exempt(action.value) {
            continue;
        }
        let comment = doc.comment(action.comment_line).unwrap_or_else(|| {
            if fallback_line_comments {
                source_lines
                    .get(action.comment_line.saturating_sub(1))
                    .and_then(|line| {
                        super::fallback::trailing_comment(line, action.continuation_quote)
                    })
                    .unwrap_or("")
            } else {
                ""
            }
        });
        if let Some(finding) =
            unpinned_finding(file, action.line, action.value, sha_re, version_re, comment)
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
        uncovered_lines: Vec::new(),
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

fn push_use<'doc>(
    doc: &'doc Document,
    source_lines: &[&str],
    key_id: usize,
    val_id: usize,
    in_flow_mapping: bool,
    alias_line: Option<usize>,
    out: &mut Vec<ActionUse<'doc>>,
) {
    let Some(value) = doc.scalar(val_id).map(str::trim).filter(|v| !v.is_empty()) else {
        return;
    };
    let (line, comment_line, continuation_quote) =
        resolve_lines(doc, source_lines, key_id, val_id, in_flow_mapping, alias_line);
    out.push(ActionUse {
        value,
        line,
        comment_line,
        continuation_quote,
    });
}

fn resolve_lines(
    doc: &Document,
    source_lines: &[&str],
    key_id: usize,
    val_id: usize,
    in_flow_mapping: bool,
    alias_line: Option<usize>,
) -> (usize, usize, Option<char>) {
    let node = &doc.nodes[val_id];
    if doc.is_alias(val_id) {
        return (alias_line.unwrap_or(node.line), node.line, None);
    }
    if !matches!(
        node.scalar_style,
        Some(ScalarStyle::Literal | ScalarStyle::Folded)
    ) {
        let quote = match node.scalar_style {
            Some(ScalarStyle::DoubleQuoted) if node.end_line > node.line => Some('"'),
            Some(ScalarStyle::SingleQuoted) if node.end_line > node.line => Some('\''),
            _ => None,
        };
        let is_quoted = matches!(
            node.scalar_style,
            Some(ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted)
        );
        let reported_line = if in_flow_mapping && is_quoted {
            doc.nodes[key_id].line
        } else {
            node.line
        };
        return (alias_line.unwrap_or(reported_line), node.end_line, quote);
    }
    let key_line = doc.nodes[key_id].line;
    let header_line = (key_line..node.line)
        .rev()
        .find(|&candidate| doc.comment(candidate).is_some())
        .or_else(|| super::fallback::block_header_line(source_lines, key_line, node.line))
        .unwrap_or(key_line);
    let last = node.end_line.min(source_lines.len());
    let content_line = (node.line..=last)
        .find(|&line_no| {
            let trimmed = source_lines[line_no - 1].trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
        .unwrap_or(node.line);
    (alias_line.unwrap_or(content_line), header_line, None)
}
