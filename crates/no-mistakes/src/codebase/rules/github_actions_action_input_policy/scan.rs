use super::policy::Compiled;
use super::RULE_ID;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::action_input_policy::scan::check_parsed;
use serde_yaml::Value;
use std::path::Path;

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    opts: &Compiled,
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    let Some(source) = super::super::read_language_source(sources, path) else {
        return Vec::new();
    };
    if !defer_suppression && crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
    {
        return Vec::new();
    }
    let mut findings = match serde_yaml::from_str::<Value>(&source) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(_) => Vec::new(),
    };
    if !defer_suppression {
        super::super::suppress_rule_findings_for_path(sources, path, &mut findings);
    }
    findings
}
