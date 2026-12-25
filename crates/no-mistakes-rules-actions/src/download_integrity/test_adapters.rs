use super::assign::prepare_max_script;
use super::judge::{scan_script, Hit};
use super::runs::{check_workflow, Policy};
use super::verify::command_verifies;
use super::{gha_kind, words, SkipAnnotationScope};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn expand_uppercase(script: &str) -> String {
    let parsed = words::parse(script);
    let bindings = super::assign::Bindings::collect(script, &parsed);
    prepare_max_script(script, &bindings, &parsed.heredoc_ranges)
        .map_or_else(|| script.to_owned(), |rewrite| rewrite.text)
}

pub(super) fn download_hits(script: &str, helpers: &[String]) -> Vec<Hit> {
    scan_script(
        script,
        words::Dialect::Bourne,
        helpers,
        false,
        false,
        None,
        Some(SkipAnnotationScope::Step),
    )
}

/// Hits for a step written for another shell, such as PowerShell.
pub(super) fn download_hits_foreign(script: &str) -> Vec<Hit> {
    scan_script(
        script,
        words::Dialect::PowerShell,
        &[],
        false,
        false,
        None,
        Some(SkipAnnotationScope::Step),
    )
}

pub(super) fn download_hits_low(script: &str, helpers: &[String]) -> Vec<Hit> {
    scan_script(
        script,
        words::Dialect::Bourne,
        helpers,
        true,
        false,
        None,
        Some(SkipAnnotationScope::Step),
    )
}

pub(super) fn check_source(
    rel: &str,
    source: &str,
    hosts: &[String],
    helpers: &[String],
) -> Vec<RuleFinding> {
    let Some(action) = gha_kind(rel) else {
        return Vec::new();
    };
    let Ok(value) = serde_yaml::from_str(source.trim_start_matches('\u{feff}')) else {
        return Vec::new();
    };
    check_workflow(
        rel,
        source,
        &value,
        action,
        &Policy {
            hosts,
            helpers,
            low: None,
            unanalyzable: Unanalyzable::Report,
            strict: false,
            skip_scope: SkipAnnotationScope::Step,
        },
    )
    .findings
}

pub(super) fn step_verifies(script: &str) -> bool {
    commands(script).iter().any(command_verifies)
}

pub(super) fn commands(script: &str) -> Vec<words::Command> {
    words::parse(script).commands
}
