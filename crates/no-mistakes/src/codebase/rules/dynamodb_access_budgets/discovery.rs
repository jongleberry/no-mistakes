use super::Options;
use no_mistakes_dynamodb_engine::budgets::{
    append_empty_required_faults, model::DynamoBudgetViolation,
};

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
