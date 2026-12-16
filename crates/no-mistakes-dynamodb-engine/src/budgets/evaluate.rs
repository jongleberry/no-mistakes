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
    super::counts::check_counts(summary, budget, violations);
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

fn check_amplification(
    s: &DynamoScenarioSummary,
    b: &DynamoScenarioBudget,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    let Some(limit) = b.max_scan_to_visible_ratio else {
        return;
    };
    let qualifier = if s.totals.evaluated_items.missing {
        "at least "
    } else {
        ""
    };
    let evaluated = s.totals.evaluated_items.minimum;
    let visible = s.totals.visible_rows.minimum;
    if s.totals.visible_rows.missing && evaluated > 0 {
        if !s.totals.evaluated_items.missing
            && visible > 0
            && evaluated as f64 / visible as f64 <= limit
        {
            return;
        }
        let msg = format!(
            "Scenario `{}` omitted `visibleRows` while evaluating {qualifier}{} items under `maxScanToVisibleRatio` ({limit:.2}).",
            s.scenario, evaluated
        );
        push_violation(s, "unknown-visible-rows", msg, violations);
    } else if visible == 0 && evaluated > 0 {
        let msg = format!(
            "Scenario `{}` evaluated {qualifier}{} items with 0 visible rows (budget maxScanToVisibleRatio={limit:.2}).",
            s.scenario, evaluated
        );
        push_violation(s, "budget-amplification", msg, violations);
    } else if visible > 0 && evaluated as f64 / visible as f64 > limit {
        let ratio = evaluated as f64 / visible as f64;
        let msg = format!(
            "Scenario `{}` scan-to-visible ratio {qualifier}{ratio:.2} ({qualifier}{}/{} rows) exceeds budget {limit:.2}.",
            s.scenario, evaluated, visible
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

pub(super) fn source_name(summary: &DynamoScenarioSummary) -> &'static str {
    match summary.source {
        super::model::DynamoMetricSource::Simulated => "simulated",
        super::model::DynamoMetricSource::Measured => "measured",
    }
}
