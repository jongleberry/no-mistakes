use super::evaluate::push_violation;
use super::model::{
    DynamoBudgetViolation, DynamoScenarioBudget, DynamoScenarioSummary,
    DynamodbAccessBudgetsOptions,
};

pub(crate) fn check_empty_required_faults(
    file: &str,
    options: &DynamodbAccessBudgetsOptions,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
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
    for (count, allowed, field, unknown, target, verb, description) in [
        (
            summary.unbounded_retry_faults,
            budget.is_some_and(|b| b.allow_unbounded_fault_retries),
            "retryBounded",
            "unknown-retry-bound",
            "unbounded-fault-retry",
            "recorded",
            "fault event(s) with unbounded retries",
        ),
        (
            summary.lost_updates,
            budget.is_some_and(|b| b.allow_lost_updates),
            "lostUpdates",
            "unknown-lost-updates",
            "lost-updates",
            "lost",
            "update(s)",
        ),
        (
            summary.duplicate_effects,
            budget.is_some_and(|b| b.allow_duplicate_effects),
            "duplicateEffects",
            "unknown-duplicate-effects",
            "duplicate-effects",
            "produced",
            "duplicate side effect(s)",
        ),
    ] {
        if allowed {
            continue;
        }
        if count.missing {
            let message = format!(
                "Scenario `{}` omitted `{field}` on a fault event. Record it to verify fault recovery.",
                summary.scenario
            );
            push_violation(summary, unknown, message, violations);
        }
        if count.minimum > 0 {
            let qualifier = if count.missing { "at least " } else { "" };
            push_violation(
                summary,
                target,
                format!(
                    "Scenario `{}` {verb} {qualifier}{} {description}.",
                    summary.scenario, count.minimum
                ),
                violations,
            );
        }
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
