use super::counts::{usage, Count};
use super::model::{
    DynamoCapacityTotal, DynamoMetricEvent, DynamoMetricsScenarioInput, DynamoScenarioSummary,
};
use std::collections::BTreeSet;

/// An omission in one event must not erase a failure observed in another.
pub(super) fn aggregate_scenario(
    file: &str,
    input: &DynamoMetricsScenarioInput,
) -> DynamoScenarioSummary {
    let (totals, access_patterns) = usage(&input.events);
    let mut unbounded_retry_faults = Count::default();
    let mut lost_updates = Count::default();
    let mut duplicate_effects = Count::default();
    let mut faults = BTreeSet::new();
    for event in &input.events {
        if let Some(kind) = event.fault {
            faults.insert(kind);
        }
        // Fault invariants require evidence for every injected fault. Explicit
        // failures on ordinary events must also remain visible.
        if event.fault.is_some() || event.retry_bounded.is_some() {
            unbounded_retry_faults.add(event.retry_bounded.map(|bounded| u64::from(!bounded)));
        }
        if event.fault.is_some() || event.lost_updates.is_some() {
            lost_updates.add(event.lost_updates);
        }
        if event.fault.is_some() || event.duplicate_effects.is_some() {
            duplicate_effects.add(event.duplicate_effects);
        }
    }

    let rows = totals.visible_rows;
    let evaluated = totals.evaluated_items;
    let scan_to_visible_ratio = (!rows.missing && rows.minimum > 0 && !evaluated.missing)
        .then_some(evaluated.minimum as f64 / rows.minimum as f64);
    let (read_capacity_units, read_capacity_min) =
        sum_capacity(&input.events, |e| e.read_capacity_units);
    let (write_capacity_units, write_capacity_min) =
        sum_capacity(&input.events, |e| e.write_capacity_units);
    DynamoScenarioSummary {
        file: file.to_owned(),
        scenario: input.scenario.clone(),
        source: input.source,
        cardinality: input.cardinality,
        totals,
        access_patterns,
        scan_to_visible_ratio,
        read_capacity_units,
        write_capacity_units,
        observed_faults: faults.into_iter().collect(),
        unbounded_retry_faults,
        lost_updates,
        duplicate_effects,
        partial: super::DynamoPartialTelemetry {
            read_capacity_min,
            write_capacity_min,
        },
    }
}

fn sum_capacity(
    events: &[DynamoMetricEvent],
    get: fn(&DynamoMetricEvent) -> Option<f64>,
) -> (DynamoCapacityTotal, Option<f64>) {
    if events.is_empty() {
        return (DynamoCapacityTotal::Unknown, None);
    }
    let mut observed_sum = 0.0f64;
    let mut saw_any = false;
    let mut all_present = true;
    for ev in events {
        match get(ev) {
            Some(val) => {
                saw_any = true;
                observed_sum += val.max(0.0);
            }
            None => all_present = false,
        }
    }
    let lower_bound = saw_any.then_some(observed_sum);
    let exact = if all_present && saw_any {
        DynamoCapacityTotal::Known(observed_sum)
    } else {
        DynamoCapacityTotal::Unknown
    };
    (exact, lower_bound)
}
