use super::RULE_ID;
use crate::codebase::ts_source::byte_offset_to_line;
use crate::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Regex;
use std::collections::HashSet;

pub(super) fn append_findings(
    rel: &str,
    content: &str,
    ts: &TsFileFacts,
    modules: &[(String, Regex)],
    emitted_offsets: &HashSet<u32>,
    findings: &mut Vec<RuleFinding>,
) {
    for target in &ts.namespaces.dynamic_require_targets {
        if emitted_offsets.contains(&target.offset) {
            continue;
        }
        let matched: Vec<&str> = modules
            .iter()
            .filter(|(label, _)| {
                target
                    .shapes
                    .iter()
                    .any(|(exact, val)| shape_can_match(*exact, val, label))
            })
            .map(|(label, _)| label.as_str())
            .collect();
        if matched.is_empty() {
            continue;
        }
        let line = byte_offset_to_line(content, target.offset as usize) as usize;
        let (import, message) = if matched.len() == 1 {
            let label = matched[0];
            (
                Some(label.to_string()),
                format!(
                    "{rel}: cannot statically determine whether dynamic `require` loads mocking library `{label}`; use a static import or configure `options.unanalyzable`"
                ),
            )
        } else {
            (
                None,
                format!(
                    "{rel}: cannot statically determine whether dynamic `require` loads a forbidden mocking library; use a static import or configure `options.unanalyzable`"
                ),
            )
        };
        findings.push(RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line,
            message,
            import,
            target: Some("unanalyzable".to_string()),
            uncovered_lines: Vec::new(),
        });
    }
}

fn shape_can_match(exact: bool, value: &str, label: &str) -> bool {
    if exact {
        return super::scan::matches_module(value, label);
    }
    if value.len() < label.len() {
        label.starts_with(value)
    } else if value.len() == label.len() {
        value == label
    } else {
        value
            .strip_prefix(label)
            .is_some_and(|rest| rest.starts_with('/'))
    }
}
