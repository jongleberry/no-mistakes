use super::check_parsed;
pub(super) use super::flags::{basename, is_assign, long_arg, short_kind};
pub(super) use super::mapping::{classify, Verdict};
pub(super) use super::publish::publish_hits;
pub(super) use super::shell::commands;
pub(super) use super::RULE_ID;
pub(super) use crate::download_integrity::gha_kind;
pub(super) use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) const WORKFLOW: &str = ".github/workflows/ci.yml";
pub(super) const ACTION: &str = ".github/actions/local/action.yml";

pub(super) fn check(rel: &str, source: &str) -> Vec<RuleFinding> {
    let Some(action) = gha_kind(rel) else {
        return Vec::new();
    };
    let source = source.trim_start_matches('\u{feff}');
    let Ok(value) = serde_yaml::from_str(source) else {
        return Vec::new();
    };
    check_parsed(rel, source, &value, action)
}

pub(super) fn spec_of(message: &str) -> String {
    message
        .split(" in `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap_or("")
        .to_string()
}

pub(super) fn nth_line(text: &str, line: usize) -> &str {
    text.lines().nth(line - 1).expect("line")
}
