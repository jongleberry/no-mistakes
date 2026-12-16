use super::evaluate::push_violation;
use super::model::{
    DynamoBudgetViolation, DynamoMetricEvent, DynamoScenarioBudget, DynamoScenarioSummary,
};
use serde::Serialize;
use std::collections::BTreeMap;

/// Keep the observed minimum for checks even if the exact total is unavailable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(into = "Option<u64>")]
pub struct Count {
    pub(super) minimum: u64,
    pub(super) missing: bool,
}

impl From<Count> for Option<u64> {
    fn from(count: Count) -> Self {
        (!count.missing).then_some(count.minimum)
    }
}

impl Count {
    pub(super) fn add(&mut self, value: Option<u64>) {
        match value {
            Some(n) => self.minimum = self.minimum.saturating_add(n),
            None => self.missing = true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoAccessPattern {
    pub operation: String,
    pub table: Option<String>,
    pub index: Option<String>,
    #[serde(flatten)]
    pub totals: Totals,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub requests: Count,
    pub pages: Count,
    pub retries: Count,
    pub evaluated_items: Count,
    pub returned_items: Count,
    pub visible_rows: Count,
}

impl Totals {
    fn record(&mut self, event: &DynamoMetricEvent) {
        self.requests.add(event.requests);
        self.pages.add(event.pages);
        self.retries.add(event.retries);
        self.evaluated_items.add(event.scanned_count);
        self.returned_items.add(event.count);
        self.visible_rows.add(event.visible_rows);
    }
}

pub(super) fn usage(events: &[DynamoMetricEvent]) -> (Totals, Vec<DynamoAccessPattern>) {
    let mut all = Totals::default();
    if events.is_empty() {
        let missing = Count {
            minimum: 0,
            missing: true,
        };
        all = Totals {
            requests: missing,
            pages: missing,
            retries: missing,
            evaluated_items: missing,
            returned_items: missing,
            visible_rows: missing,
        };
    }
    let mut groups = BTreeMap::new();
    for event in events {
        all.record(event);
        let key = (&event.operation, &event.table, &event.index);
        groups
            .entry(key)
            .or_insert_with(Totals::default)
            .record(event);
    }
    let patterns = groups
        .into_iter()
        .map(|((operation, table, index), totals)| DynamoAccessPattern {
            operation: operation.clone(),
            table: table.clone(),
            index: index.clone(),
            totals,
        })
        .collect();
    (all, patterns)
}

pub(super) fn check_counts(
    s: &DynamoScenarioSummary,
    b: &DynamoScenarioBudget,
    out: &mut Vec<DynamoBudgetViolation>,
) {
    for (count, limit, target, unknown, label, field) in [
        (
            s.totals.requests,
            b.max_requests,
            "budget-requests",
            "unknown-requests",
            "requests",
            "requests",
        ),
        (
            s.totals.pages,
            b.max_pages,
            "budget-pages",
            "unknown-pages",
            "pages",
            "pages",
        ),
        (
            s.totals.retries,
            b.max_retries,
            "budget-retries",
            "unknown-retries",
            "retries",
            "retries",
        ),
        (
            s.totals.evaluated_items,
            b.max_evaluated_items,
            "budget-evaluated-items",
            "unknown-evaluated-items",
            "evaluated items",
            "scannedCount",
        ),
    ] {
        if let Some(limit) = limit.filter(|&max| count.minimum > max) {
            let qualifier = if count.missing { "at least " } else { "" };
            push_violation(
                s,
                target,
                format!(
                    "Scenario `{}` ({}) recorded {qualifier}{} {label}, exceeding budget {limit}.",
                    s.scenario,
                    super::evaluate::source_name(s),
                    count.minimum
                ),
                out,
            );
        }
        let ratio = field == "scannedCount" && b.max_scan_to_visible_ratio.is_some();
        if count.missing && (limit.is_some() || ratio) {
            let message = format!(
                "Scenario `{}` omitted `{field}` on one or more events. Record it to verify the budget.",
                s.scenario
            );
            push_violation(s, unknown, message, out);
        }
    }
}
