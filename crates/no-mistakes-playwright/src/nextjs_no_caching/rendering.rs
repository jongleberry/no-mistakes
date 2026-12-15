use super::{NextjsCachingFinding, RULE_ID};
use no_mistakes_rule_kernel::disable_comments::{has_disable_comment, has_disable_file_comment};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub fn findings_for_file(
    root: &Path,
    path: &Path,
    source: &str,
    cache_facts: &[NextjsCachingFinding],
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    if !defer_suppression && has_disable_file_comment(source, RULE_ID) {
        return Vec::new();
    }
    let file = relative_slash_path(root, path);
    cache_facts
        .iter()
        .filter(|finding| {
            defer_suppression || !has_disable_comment(source, finding.line as u32, RULE_ID)
        })
        .map(|finding| project_finding(&file, finding))
        .collect()
}

pub fn project_finding(file: &str, finding: &NextjsCachingFinding) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: finding.line,
        message: finding.message.clone(),
        import: None,
        target: None,
    }
}

pub fn append_diagnostics(
    diagnostics: &mut no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics,
    root: &Path,
    path: &Path,
    source: &str,
    cache_facts: &[NextjsCachingFinding],
    policy: no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis,
    defer_suppression: bool,
) {
    let file = relative_slash_path(root, path);
    if !defer_suppression && has_disable_file_comment(source, RULE_ID) {
        return;
    }
    for raw in cache_facts
        .iter()
        .filter(|raw| defer_suppression || !has_disable_comment(source, raw.line as u32, RULE_ID))
    {
        let finding = project_finding(&file, raw);
        if raw.unanalyzable {
            diagnostics.unanalyzable(policy.unanalyzable, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
}
