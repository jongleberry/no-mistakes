mod aggregate;
mod evaluate;
mod faults;
pub mod model;
pub mod sanitize;

use aggregate::aggregate_scenario;
use anyhow::Result;
use evaluate::evaluate_scenario;
use model::{
    DynamoBudgetViolation, DynamoMetricsInput, DynamoScenarioSummary, DynamodbAccessBudgetsOptions,
    DynamodbBudgetsReport,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct DynamoPartialTelemetry {
    pub read_capacity_min: Option<f64>,
    pub write_capacity_min: Option<f64>,
    pub missing_visible_rows: bool,
}

/// Aggregate sanitized DynamoDB runtime/synthetic metrics and check budgets.
pub fn evaluate_metrics_report(
    inputs: &[(String, DynamoMetricsInput)],
    options: &DynamodbAccessBudgetsOptions,
) -> Result<DynamodbBudgetsReport> {
    options.validate()?;
    let mut scenarios: Vec<DynamoScenarioSummary> = Vec::new();
    for (file, input) in inputs {
        for scenario in &input.scenarios {
            scenarios.push(aggregate_scenario(file, scenario));
        }
    }
    if let Some(inline) = &options.metrics {
        for scenario in &inline.scenarios {
            scenarios.push(aggregate_scenario("<inline-options>", scenario));
        }
    }
    scenarios.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.scenario.cmp(&b.scenario))
    });

    let mut violations = Vec::new();
    if scenarios.is_empty() && (!inputs.is_empty() || options.metrics.is_some()) {
        let file = inputs
            .first()
            .map_or("<inline-options>", |(f, _)| f.as_str());
        faults::check_empty_required_faults(file, options, &mut violations);
    } else {
        for summary in &scenarios {
            evaluate_scenario(summary, options, &mut violations);
        }
    }
    violations.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.scenario.cmp(&b.scenario))
            .then_with(|| a.target.cmp(&b.target))
    });

    Ok(DynamodbBudgetsReport {
        scenarios,
        violations,
    })
}

/// Convert budget report violations into deterministic `RuleFinding` entries.
pub fn violations_to_findings(rule_id: &str, report: &DynamodbBudgetsReport) -> Vec<RuleFinding> {
    report
        .violations
        .iter()
        .map(|v| RuleFinding {
            rule: rule_id.to_owned(),
            file: v.file.clone(),
            line: 1,
            message: v.message.clone(),
            import: None,
            target: Some(v.target.clone()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
        .collect()
}

/// Append missing-fault violations when discovery expected fault metrics but matched none.
pub fn append_empty_required_faults(
    file: &str,
    options: &DynamodbAccessBudgetsOptions,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    faults::check_empty_required_faults(file, options, violations);
}
