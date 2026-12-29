use super::{RuleFinding, RULE_ID};
use crate::yaml_document::Document;
use regex::Regex;

mod collect;
mod resolve;
use collect::collect_uses_from_root;
use resolve::push_use;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ActionUse<'doc> {
    pub(super) key_id: usize,
    pub(super) value: &'doc str,
    pub(super) authored_line: usize,
    pub(super) line: usize,
    pub(super) comment_line: usize,
    pub(super) continuation_quote: Option<char>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CollectedActionUse<'a> {
    pub(crate) key_id: usize,
    pub(crate) value: &'a str,
    pub(crate) authored_line: usize,
    pub(crate) line: usize,
    pub(crate) comment: &'a str,
}

pub(crate) fn collect_action_uses<'a>(
    doc: &'a Document,
    start_root: usize,
    fallback_line_comments: bool,
    content: &'a str,
) -> (Vec<CollectedActionUse<'a>>, Vec<usize>) {
    let source_lines: Vec<&str> = content.lines().collect();
    let (actions, incomplete) = collect_uses_from_root(doc, start_root, &source_lines);
    let collected = actions
        .into_iter()
        .map(|action| {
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
            CollectedActionUse {
                key_id: action.key_id,
                value: action.value,
                authored_line: action.authored_line,
                line: action.line,
                comment,
            }
        })
        .collect();
    (collected, incomplete)
}

struct UsesContext<'a> {
    doc: &'a Document,
    start_root: usize,
    fallback_line_comments: bool,
    content: &'a str,
    file: &'a str,
    sha_re: &'a Regex,
    version_re: &'a Regex,
}

pub(super) fn append_uses(
    doc: &Document,
    content: &str,
    file: &str,
    sha_re: &Regex,
    version_re: &Regex,
    findings: &mut Vec<RuleFinding>,
) {
    append_uses_slice(
        &UsesContext {
            doc,
            start_root: 0,
            fallback_line_comments: false,
            content,
            file,
            sha_re,
            version_re,
        },
        findings,
    );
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
    append_uses_slice(
        &UsesContext {
            doc,
            start_root,
            fallback_line_comments: true,
            content,
            file,
            sha_re,
            version_re,
        },
        findings,
    );
}

fn append_uses_slice(context: &UsesContext<'_>, findings: &mut Vec<RuleFinding>) {
    let UsesContext {
        doc,
        start_root,
        fallback_line_comments,
        content,
        file,
        sha_re,
        version_re,
    } = *context;
    let (actions, incomplete) =
        collect_action_uses(doc, start_root, fallback_line_comments, content);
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
        if let Some(finding) = unpinned_finding(
            file,
            action.line,
            action.value,
            sha_re,
            version_re,
            action.comment,
        ) {
            findings.push(finding);
        }
    }
}

pub(super) fn exempt(uses_value: &str) -> bool {
    uses_value.starts_with("./")
        || (uses_value.starts_with("$/") && !uses_value.contains('@'))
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
