mod aggregate;
mod counts;
mod empty;
mod evaluate;
mod faults;
pub mod model;
pub mod sanitize;
mod validate;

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
}

/// Aggregate sanitized DynamoDB runtime/synthetic metrics and check budgets.
pub fn evaluate_metrics_report(
    inputs: &[(String, DynamoMetricsInput)],
    options: &DynamodbAccessBudgetsOptions,
) -> Result<DynamodbBudgetsReport> {
    anyhow::ensure!(
        !inputs.is_empty() || options.metrics.is_some(),
        "DynamoDB budgets require a metrics source"
    );
    evaluate(inputs, options, None)
}

/// A rejected file may contain an otherwise absent scenario. Only infer absence
/// when every selected file was loaded. Recorded scenarios remain checkable.
pub fn evaluate_loaded_metrics(
    inputs: &[(String, DynamoMetricsInput)],
    options: &DynamodbAccessBudgetsOptions,
    selected_files: usize,
) -> Result<DynamodbBudgetsReport> {
    evaluate(inputs, options, Some(selected_files))
}

// Standalone inputs are complete. Rule discovery can reject files and its
// aggregate findings must stay independent of individual file suppressions.
fn evaluate(
    inputs: &[(String, DynamoMetricsInput)],
    options: &DynamodbAccessBudgetsOptions,
    selected_files: Option<usize>,
) -> Result<DynamodbBudgetsReport> {
    options.validate()?;
    let mut scenarios: Vec<DynamoScenarioSummary> = Vec::new();
    let mut violations = Vec::new();
    let files = inputs.iter().map(|(file, input)| (file.as_str(), input));
    let inline = options
        .metrics
        .iter()
        .map(|input| ("<inline-options>", input));
    for (file, input) in files.chain(inline) {
        if input.scenarios.is_empty() {
            empty::check_empty_costs(file, options, &mut violations);
        }
        for scenario in &input.scenarios {
            scenarios.push(aggregate_scenario(file, scenario));
        }
    }
    scenarios.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.scenario.cmp(&b.scenario))
    });

    for summary in &scenarios {
        evaluate_scenario(summary, options, &mut violations);
    }
    if selected_files.is_none_or(|count| count == inputs.len())
        && (!inputs.is_empty() || options.metrics.is_some())
    {
        let origin = match inputs.first() {
            None => "<inline-options>",
            Some((path, _)) if selected_files.is_none() && scenarios.is_empty() => path,
            Some(_) => "<discovery>",
        };
        check_required_scenarios(origin, &scenarios, options, &mut violations);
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

fn check_required_scenarios(
    origin: &str,
    scenarios: &[DynamoScenarioSummary],
    options: &DynamodbAccessBudgetsOptions,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    if scenarios.is_empty() {
        return faults::check_empty_required_faults(origin, options, violations);
    }
    for budget in &options.budgets {
        let Some(name) = &budget.scenario else {
            continue;
        };
        if !budget.required_faults.is_empty() && !scenarios.iter().any(|s| s.scenario == *name) {
            violations.push(DynamoBudgetViolation {
                file: origin.to_owned(),
                scenario: name.clone(),
                target: "missing-fault-scenario".to_owned(),
                message: format!(
                    "No DynamoDB metrics recorded for scenario `{name}`. Record the scenario with its required contention faults."
                ),
            });
        }
    }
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
