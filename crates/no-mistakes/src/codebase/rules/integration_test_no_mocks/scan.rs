use super::{strings, strip, CompiledOptions, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{byte_offset_to_line, relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Regex;
use std::path::Path;

pub(super) fn check_file_with_sources(
    root: &Path,
    path: &Path,
    compiled: &CompiledOptions,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Vec<RuleFinding> {
    let content = match super::super::source_access::read_selected_source(
        root, path, RULE_ID, sources, session,
    ) {
        Ok(content) => content,
        Err(finding) => return vec![*finding],
    };
    let rel = relative_slash_path(root, path);
    let comments_removed = strip::comments_and_regex_literals(&content);
    module_findings(&rel, &comments_removed, &compiled.modules)
}

fn module_findings(
    rel: &str,
    comments_removed: &str,
    modules: &[(String, Regex)],
) -> Vec<RuleFinding> {
    modules
        .iter()
        .flat_map(|(label, regex)| {
            regex
                .find_iter(comments_removed)
                .filter(|matched| {
                    !strings::is_inside_string(comments_removed.as_bytes(), matched.start())
                })
                .map(|matched| RuleFinding {
                    causes: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.to_string(),
                    line: byte_offset_to_line(comments_removed, matched.start()) as usize,
                    message: format!(
                        "{rel}: integration tests must not use mocking libraries (`{label}`); use real dependencies and test helpers instead"
                    ),
                    import: Some(label.clone()),
                    target: None,
                    uncovered_lines: Vec::new(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
