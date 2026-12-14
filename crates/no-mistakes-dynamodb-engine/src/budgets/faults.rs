use super::evaluate::push_violation;
use super::model::{
    DynamoBudgetViolation, DynamoMetricsInput, DynamoScenarioBudget, DynamoScenarioSummary,
    DynamodbAccessBudgetsOptions,
};

pub(super) fn check_empty_required_faults(
    inputs: &[(String, DynamoMetricsInput)],
    options: &DynamodbAccessBudgetsOptions,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    let file = inputs
        .first()
        .map_or("<inline-options>", |(f, _)| f.as_str());
    for budget in options.budgets.iter().chain(options.default_budget.iter()) {
        for req in &budget.required_faults {
            let fault_name = serde_json::to_value(req)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            violations.push(DynamoBudgetViolation {
                file: file.to_owned(),
                scenario: budget
                    .scenario
                    .clone()
                    .unwrap_or_else(|| "<none>".to_owned()),
                target: "missing-fault-scenario".to_owned(),
                message: format!(
                    "No DynamoDB metrics scenarios were recorded; required contention fault `{fault_name}` did not run."
                ),
            });
        }
    }
}

pub(super) fn check_fault_invariants(
    summary: &DynamoScenarioSummary,
    budget: Option<&DynamoScenarioBudget>,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    if summary.unbounded_retry_faults > 0
        && !budget.is_some_and(|b| b.allow_unbounded_fault_retries)
    {
        push_violation(
            summary,
            "unbounded-fault-retry",
            format!(
                "Scenario `{}` recorded {} fault event(s) with unbounded retries.",
                summary.scenario, summary.unbounded_retry_faults
            ),
            violations,
        );
    }
    if summary.lost_updates > 0 && !budget.is_some_and(|b| b.allow_lost_updates) {
        push_violation(
            summary,
            "lost-updates",
            format!(
                "Scenario `{}` lost {} update(s).",
                summary.scenario, summary.lost_updates
            ),
            violations,
        );
    }
    if summary.duplicate_effects > 0 && !budget.is_some_and(|b| b.allow_duplicate_effects) {
        push_violation(
            summary,
            "duplicate-effects",
            format!(
                "Scenario `{}` produced {} duplicate side effect(s).",
                summary.scenario, summary.duplicate_effects
            ),
            violations,
        );
    }
    if let Some(b) = budget {
        for req in &b.required_faults {
            if !summary.observed_faults.contains(req) {
                push_violation(
                    summary,
                    "missing-fault-scenario",
                    format!(
                        "Scenario `{}` is missing required contention fault `{}`.",
                        summary.scenario,
                        serde_json::to_value(req)
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_owned))
                            .unwrap_or_default()
                    ),
                    violations,
                );
            }
        }
    }
}
