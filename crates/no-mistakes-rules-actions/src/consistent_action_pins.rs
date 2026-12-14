use crate::pinned_hash::yaml_uses::collect_action_uses;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use rustc_hash::FxHashSet;
use serde::Deserialize;
use std::path::Path;

mod candidates;
mod evaluate;
mod parse;

pub use crate::pinned_hash::build_exclude_globset;
pub use evaluate::{evaluate_pins, evaluate_pins_with_suppression};
pub use parse::parse_action_pin;

pub const RULE_ID: &str = "github-actions-consistent-action-pins";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub exclude_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionPin {
    pub action: String,
    pub sha: String,
    pub file: String,
    pub line: usize,
    pub version_comment: Option<String>,
    pub suppressed: bool,
}

#[derive(Debug, Default)]
pub struct FileCollection {
    pub pins: Vec<ActionPin>,
    pub findings: Vec<RuleFinding>,
}

pub struct ParsedYamlInput<'a> {
    pub path: &'a Path,
    pub root: &'a Path,
    pub file: &'a str,
    pub doc: &'a Document,
    pub incomplete_line: Option<usize>,
    pub recovery: Option<&'a Document>,
    pub content: &'a str,
}

pub fn is_workflow_or_action_path(rel: &str, path: &Path) -> bool {
    let ext = path.extension().and_then(|extension| extension.to_str());
    matches!(ext, Some("yml" | "yaml"))
        && (rel.starts_with(".github/workflows/")
            || (rel.starts_with(".github/actions/")
                && (rel.ends_with("/action.yml") || rel.ends_with("/action.yaml"))))
}

pub fn collect_parsed_yaml(input: ParsedYamlInput<'_>) -> FileCollection {
    let ParsedYamlInput {
        path,
        root,
        file,
        doc,
        incomplete_line,
        recovery,
        content,
    } = input;
    let mut out = FileCollection::default();
    collect_slice(doc, 0, false, content, file, &mut out);
    if incomplete_line.is_some() {
        if let Some(comment_free) = recovery {
            collect_slice(
                comment_free,
                doc.roots().len(),
                true,
                content,
                file,
                &mut out,
            );
        }
        out.findings.push(unanalyzable_source(
            root,
            path,
            RULE_ID,
            "cannot parse YAML with comment locations".to_string(),
        ));
    }
    out
}

pub fn malformed_yaml_finding(path: &Path, root: &Path, error: &str) -> RuleFinding {
    unanalyzable_source(root, path, RULE_ID, format!("cannot parse YAML: {error}"))
}

fn collect_slice(
    doc: &Document,
    start_root: usize,
    fallback_line_comments: bool,
    content: &str,
    file: &str,
    out: &mut FileCollection,
) {
    let (actions, incomplete) =
        collect_action_uses(doc, start_root, fallback_line_comments, content);
    out.findings.extend(incomplete.into_iter().map(|line| RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: "cannot verify github-actions-consistent-action-pins: YAML action traversal exceeded its budget; simplify nested aliases so this check can verify the file".to_string(),
        import: None,
        target: Some("unanalyzable".to_string()),
    }));
    // Aliased containers revisit the same key. Distinct flow steps can share a line.
    let mut declarations = FxHashSet::default();
    for item in actions {
        if !declarations.insert(item.key_id) {
            continue;
        }
        let Some((action, sha)) = parse_action_pin(item.value) else {
            continue;
        };
        let version_comment = parse::parse_version_comment(item.comment).map(|(_, label)| label);
        out.pins.push(ActionPin {
            action,
            sha,
            file: file.to_string(),
            line: doc.nodes[item.key_id].line,
            version_comment,
            suppressed: false,
        });
    }
}

#[cfg(test)]
mod edge_tests;
#[cfg(test)]
mod tests;
