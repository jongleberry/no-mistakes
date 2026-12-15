use super::super::extract::{extract_named_destinations_from_program, ExtractedDestinations};
use super::super::scan::{check_named_section as check, NamedCheck};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;

pub fn extract_named_destinations(path: &Path, source: &str, name: &str) -> ExtractedDestinations {
    extract_named_destinations_with(path, source, name, false)
}

pub fn check_named_section(
    rel: &str,
    source: &str,
    config_path: &Path,
    name: &str,
    kind: &str,
    route_set: &BTreeSet<String>,
    app_root_label: &str,
) -> Vec<RuleFinding> {
    let extracted = extract_named_destinations(config_path, source, name);
    check(NamedCheck {
        rel,
        source,
        name,
        kind,
        extracted: &extracted,
        route_set,
        app_root_label,
        analysis: no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis {
            effort: no_mistakes_rule_kernel::config::analysis_policy::Effort::Max,
            unanalyzable: no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable::Report,
        },
    })
    .findings
}

pub fn extract_named_destinations_with(
    path: &Path,
    source: &str,
    name: &str,
    literals_only: bool,
) -> ExtractedDestinations {
    no_mistakes_ts_facts::ast::with_program(path, source, |program, source| {
        extract_named_destinations_from_program(program, source, name, literals_only)
    })
    .unwrap_or_default()
}
