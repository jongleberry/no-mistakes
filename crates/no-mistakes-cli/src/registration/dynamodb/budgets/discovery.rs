use super::Options;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_dynamodb_engine::budgets::{
    append_empty_required_faults, model::DynamoBudgetViolation,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn report_empty(options: &Options, violations: &mut Vec<DynamoBudgetViolation>) {
    let missing_source = options.include.is_empty() && options.exclude.is_empty();
    if !missing_source {
        append_empty_required_faults("<discovery>", options, violations);
        if !violations.is_empty() {
            return;
        }
    }
    let (target, message) = if missing_source {
        ("missing-metrics-source", "DynamoDB budgets need a metrics source. Configure metricsPaths, include, exclude or inline metrics.")
    } else {
        ("unmatched-metrics", "No DynamoDB metrics files matched discovery. Check the configured globs and project roots.")
    };
    violations.push(DynamoBudgetViolation {
        file: "<discovery>".to_owned(),
        scenario: "<none>".to_owned(),
        target: target.to_owned(),
        message: message.to_owned(),
    });
}

/// A finding about options has no metrics file. It belongs to the option that names
/// the metrics, or to the rule entry when no option does.
pub(super) fn locate_in_config(
    (root, config, sources, rule): (&Path, &NoMistakesConfig, &SourceStore, &RuleDef),
    finding: &mut RuleFinding,
) {
    if !matches!(finding.file.as_str(), "<discovery>" | "<inline-options>") {
        return;
    }
    let anchor = ConfigAnchor::resolve(root, config, Some(sources), rule);
    let option = ["metricsPaths", "include", "exclude", "metrics"]
        .into_iter()
        .find(|option| rule.options.get(option).is_some())
        .unwrap_or("metricsPaths");
    finding.file = anchor.file().to_owned();
    finding.line = anchor.option_line(option);
}

pub(super) fn is_metrics_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e, "json" | "yml" | "yaml"))
}

pub(super) fn is_unanalyzable(target: Option<&str>) -> bool {
    matches!(
        target,
        Some(
            "unknown-visible-rows"
                | "missing-metrics-source"
                | "unmatched-metrics"
                | "unknown-requests"
                | "unknown-pages"
                | "unknown-retries"
                | "unknown-evaluated-items"
                | "unknown-retry-bound"
                | "unknown-duplicate-effects"
                | "unknown-lost-updates"
        )
    )
}
