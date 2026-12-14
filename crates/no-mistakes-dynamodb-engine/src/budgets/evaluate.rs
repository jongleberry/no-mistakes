use super::model::{
    DynamoBudgetViolation, DynamoCapacityTotal, DynamoScenarioBudget, DynamoScenarioSummary,
    DynamodbAccessBudgetsOptions,
};

pub(super) fn evaluate_scenario(
    summary: &DynamoScenarioSummary,
    options: &DynamodbAccessBudgetsOptions,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    let budget = resolve_budget(&summary.scenario, options);
    super::faults::check_fault_invariants(summary, budget, violations);
    let Some(budget) = budget else {
        return;
    };
    check_u64_cap(
        summary,
        "budget-requests",
        "requests",
        summary.requests,
        budget.max_requests,
        violations,
    );
    check_u64_cap(
        summary,
        "budget-pages",
        "pages",
        summary.pages,
        budget.max_pages,
        violations,
    );
    check_u64_cap(
        summary,
        "budget-retries",
        "retries",
        summary.retries,
        budget.max_retries,
        violations,
    );
    check_u64_cap(
        summary,
        "budget-evaluated-items",
        "evaluated items",
        summary.evaluated_items,
        budget.max_evaluated_items,
        violations,
    );
    check_amplification(summary, budget, violations);
    check_capacity(summary, budget, true, violations);
    check_capacity(summary, budget, false, violations);
}

fn resolve_budget<'a>(
    scenario: &str,
    options: &'a DynamodbAccessBudgetsOptions,
) -> Option<&'a DynamoScenarioBudget> {
    options
        .budgets
        .iter()
        .find(|b| b.scenario.as_deref() == Some(scenario))
        .or_else(|| options.budgets.iter().find(|b| b.scenario.is_none()))
        .or(options.default_budget.as_ref())
}

pub(super) fn push_violation(
    s: &DynamoScenarioSummary,
    target: &str,
    msg: String,
    out: &mut Vec<DynamoBudgetViolation>,
) {
    out.push(DynamoBudgetViolation {
        file: s.file.clone(),
        scenario: s.scenario.clone(),
        target: target.to_owned(),
        message: msg,
    });
}

fn check_u64_cap(
    s: &DynamoScenarioSummary,
    target: &str,
    label: &str,
    actual: u64,
    max: Option<u64>,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    if let Some(limit) = max.filter(|&l| actual > l) {
        push_violation(
            s,
            target,
            format!(
                "Scenario `{}` ({}) recorded {actual} {label}, exceeding budget {limit}.",
                s.scenario,
                source_name(s)
            ),
            violations,
        );
    }
}

fn check_amplification(
    s: &DynamoScenarioSummary,
    b: &DynamoScenarioBudget,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    let Some(limit) = b.max_scan_to_visible_ratio else {
        return;
    };
    if s.partial.missing_visible_rows && s.evaluated_items > 0 {
        if s.visible_rows > 0 && s.evaluated_items as f64 / s.visible_rows as f64 <= limit {
            return;
        }
        let msg = format!(
            "Scenario `{}` omitted `visibleRows` while evaluating {} items under `maxScanToVisibleRatio` ({limit:.2}).",
            s.scenario, s.evaluated_items
        );
        push_violation(s, "unknown-visible-rows", msg, violations);
    } else if s.visible_rows == 0 && s.evaluated_items > 0 {
        let msg = format!(
            "Scenario `{}` evaluated {} items with 0 visible rows (budget maxScanToVisibleRatio={limit:.2}).",
            s.scenario, s.evaluated_items
        );
        push_violation(s, "budget-amplification", msg, violations);
    } else if let Some(ratio) = s.scan_to_visible_ratio.filter(|&r| r > limit) {
        let msg = format!(
            "Scenario `{}` scan-to-visible ratio {ratio:.2} ({}/{} rows) exceeds budget {limit:.2}.",
            s.scenario, s.evaluated_items, s.visible_rows
        );
        push_violation(s, "budget-amplification", msg, violations);
    }
}

fn check_capacity(
    s: &DynamoScenarioSummary,
    budget: &DynamoScenarioBudget,
    is_read: bool,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    let (target, label, total, observed_min, max) = if is_read {
        (
            "budget-read-capacity",
            "readCapacityUnits",
            s.read_capacity_units,
            s.partial.read_capacity_min,
            budget.max_read_capacity_units,
        )
    } else {
        (
            "budget-write-capacity",
            "writeCapacityUnits",
            s.write_capacity_units,
            s.partial.write_capacity_min,
            budget.max_write_capacity_units,
        )
    };
    if matches!(total, DynamoCapacityTotal::Unknown) && budget.require_capacity_known {
        push_violation(
            s,
            "unknown-capacity",
            format!(
                "Scenario `{}` left {label} as unknown while requireCapacityKnown is enabled.",
                s.scenario
            ),
            violations,
        );
    }
    let Some(limit) = max else {
        return;
    };
    match (total, observed_min) {
        (DynamoCapacityTotal::Known(actual), _) if actual > limit => push_violation(
            s,
            target,
            format!(
                "Scenario `{}` consumed {actual:.2} {label}, exceeding budget {limit:.2}.",
                s.scenario
            ),
            violations,
        ),
        (DynamoCapacityTotal::Unknown, Some(min_actual)) if min_actual > limit => push_violation(
            s,
            target,
            format!(
                "Scenario `{}` consumed at least {min_actual:.2} {label} across reported events, exceeding budget {limit:.2}.",
                s.scenario
            ),
            violations,
        ),
        _ => {}
    }
}

fn source_name(summary: &DynamoScenarioSummary) -> &'static str {
    match summary.source {
        super::model::DynamoMetricSource::Simulated => "simulated",
        super::model::DynamoMetricSource::Measured => "measured",
    }
}
