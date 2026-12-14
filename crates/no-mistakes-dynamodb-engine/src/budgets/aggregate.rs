use super::model::{
    DynamoCapacityTotal, DynamoFaultKind, DynamoMetricEvent, DynamoMetricsScenarioInput,
    DynamoScenarioSummary,
};
use std::collections::BTreeSet;

/// Aggregate one scenario's events without synthesizing unknown capacities as zero.
pub(super) fn aggregate_scenario(
    file: &str,
    input: &DynamoMetricsScenarioInput,
) -> DynamoScenarioSummary {
    let mut requests = 0u64;
    let mut pages = 0u64;
    let mut retries = 0u64;
    let mut evaluated_items = 0u64;
    let mut returned_items = 0u64;
    let mut visible_rows = 0u64;
    let mut unbounded_retry_faults = 0u64;
    let mut lost_updates = 0u64;
    let mut duplicate_effects = 0u64;
    let mut faults = BTreeSet::new();

    for ev in &input.events {
        requests = requests.saturating_add(ev.requests);
        pages = pages.saturating_add(ev.pages);
        retries = retries.saturating_add(ev.retries);
        evaluated_items = evaluated_items.saturating_add(ev.scanned_count);
        returned_items = returned_items.saturating_add(ev.count);
        visible_rows = visible_rows.saturating_add(ev.visible_rows);
        lost_updates = lost_updates.saturating_add(ev.lost_updates);
        duplicate_effects = duplicate_effects.saturating_add(ev.duplicate_effects);
        record_fault(ev, &mut faults, &mut unbounded_retry_faults);
    }

    let scan_to_visible_ratio = if visible_rows > 0 {
        Some(evaluated_items as f64 / visible_rows as f64)
    } else {
        None
    };

    DynamoScenarioSummary {
        file: file.to_owned(),
        scenario: input.scenario.clone(),
        source: input.source,
        cardinality: input.cardinality,
        requests,
        pages,
        retries,
        evaluated_items,
        returned_items,
        visible_rows,
        scan_to_visible_ratio,
        read_capacity_units: sum_capacity(&input.events, |e| e.read_capacity_units),
        write_capacity_units: sum_capacity(&input.events, |e| e.write_capacity_units),
        observed_faults: faults.into_iter().collect(),
        unbounded_retry_faults,
        lost_updates,
        duplicate_effects,
    }
}

fn record_fault(
    ev: &DynamoMetricEvent,
    faults: &mut BTreeSet<DynamoFaultKind>,
    unbounded: &mut u64,
) {
    if let Some(kind) = ev.fault {
        faults.insert(kind);
    }
    if ev.retry_bounded == Some(false) {
        *unbounded = unbounded.saturating_add(1);
    }
}

fn sum_capacity(
    events: &[DynamoMetricEvent],
    get: fn(&DynamoMetricEvent) -> Option<f64>,
) -> DynamoCapacityTotal {
    if events.is_empty() {
        return DynamoCapacityTotal::Unknown;
    }
    let mut total = 0.0f64;
    for ev in events {
        let Some(val) = get(ev) else {
            return DynamoCapacityTotal::Unknown;
        };
        total += val;
    }
    DynamoCapacityTotal::Known(total)
}
