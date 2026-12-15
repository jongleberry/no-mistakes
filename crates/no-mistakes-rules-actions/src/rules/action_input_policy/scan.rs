use super::super::host::ActionsRuleHost;
use crate::action_input_policy::policy::Compiled;
use crate::action_input_policy::scan::check_parsed;
use crate::action_input_policy::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;
use serde_yaml::Value;
use std::path::Path;

pub(super) fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    opts: &Compiled,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(host.root(), path);
    let Some(source) = read_language_source(host, path) else {
        return Vec::new();
    };
    if !defer_suppression && host.has_disable_file_comment(&source, RULE_ID) {
        return Vec::new();
    }
    let mut findings = match serde_yaml::from_str::<Value>(&source) {
        Ok(value) => check_parsed(&rel, &source, &value, opts),
        Err(_) => Vec::new(),
    };
    if !defer_suppression {
        host.suppress_for_path(path, &mut findings);
    }
    findings
}
