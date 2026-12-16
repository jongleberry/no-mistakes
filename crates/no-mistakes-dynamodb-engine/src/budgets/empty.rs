use super::model::{DynamoBudgetViolation, DynamoScenarioBudget, DynamodbAccessBudgetsOptions};

pub(super) fn check_empty_costs(
    file: &str,
    options: &DynamodbAccessBudgetsOptions,
    violations: &mut Vec<DynamoBudgetViolation>,
) {
    for budget in options
        .budgets
        .iter()
        .chain(options.default_budget.iter())
        .filter(|b| has_cost_limits(b))
    {
        let name = budget.scenario.as_deref().unwrap_or("<default>");
        let message = format!("No DynamoDB scenarios were recorded for the `{name}` cost budget. Supply metrics with at least one scenario.");
        violations.push(DynamoBudgetViolation {
            file: file.to_owned(),
            scenario: name.to_owned(),
            target: "missing-cost-scenario".to_owned(),
            message,
        });
    }
}

fn has_cost_limits(b: &DynamoScenarioBudget) -> bool {
    b.max_requests.is_some()
        || b.max_pages.is_some()
        || b.max_retries.is_some()
        || b.max_evaluated_items.is_some()
        || b.max_scan_to_visible_ratio.is_some()
        || b.max_read_capacity_units.is_some()
        || b.max_write_capacity_units.is_some()
        || b.require_capacity_known
}
