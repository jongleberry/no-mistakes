use super::RULE_ID;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn check_workflow(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Vec<RuleFinding> {
    let relative = relative_slash_path(root, path);
    if !no_mistakes_rules_actions::no_insta_snapshot_updates::is_workflow_file(&relative) {
        return Vec::new();
    }
    let source = match source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => return vec![*finding],
    };
    match sources.parse_yaml_path(path) {
        Ok(yaml) => no_mistakes_rules_actions::no_insta_snapshot_updates::check_workflow(
            &relative, &source, &yaml,
        ),
        Err(err) => vec![finding(
            &relative,
            err.line(),
            "unanalyzable",
            format!(
                "workflow YAML could not be parsed ({err}), so `INSTA_UPDATE` settings cannot be checked statically. Fix the YAML syntax or suppress this file."
            ),
        )],
    }
}

fn finding(relative: &str, line: usize, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file: relative.into(),
        line,
        message,
        import: None,
        target: Some(target.into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}