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
    check_capacity(
        summary,
        "budget-read-capacity",
        "readCapacityUnits",
        summary.read_capacity_units,
        budget.max_read_capacity_units,
        budget.require_capacity_known,
        violations,
    );
    check_capacity(
        summary,
        "budget-write-capacity",
        "writeCapacityUnits",
        summary.write_capacity_units,
        budget.max_write_capacity_units,
        budget.require_capacity_known,
        violations,
    );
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
    if s.visible_rows == 0 && s.evaluated_items > 0 {
        let msg = format!("Scenario `{}` evaluated {} items with 0 visible rows (budget maxScanToVisibleRatio={limit:.2}).", s.scenario, s.evaluated_items);
        push_violation(s, "budget-amplification", msg, violations);
    } else if let Some(ratio) = s.scan_to_visible_ratio.filter(|&r| r > limit) {
        let msg = format!("Scenario `{}` scan-to-visible ratio {ratio:.2} ({}/{} rows) exceeds budget {limit:.2}.", s.scenario, s.evaluated_items, s.visible_rows);
        push_violation(s, "budget-amplification", msg, violations);
    }
}

fn check_capacity(
    s: &DynamoScenarioSummary,
    target: &str,
    label: &str,
    total: DynamoCapacityTotal,
    max: Option<f64>,
    require_known: bool,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    match (total, max) {
        (DynamoCapacityTotal::Unknown, _) if require_known => push_violation(
            s,
            "unknown-capacity",
            format!(
                "Scenario `{}` left {label} as unknown while requireCapacityKnown is enabled.",
                s.scenario
            ),
            violations,
        ),
        (DynamoCapacityTotal::Known(actual), Some(limit)) if actual > limit => push_violation(
            s,
            target,
            format!(
                "Scenario `{}` consumed {actual:.2} {label}, exceeding budget {limit:.2}.",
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
