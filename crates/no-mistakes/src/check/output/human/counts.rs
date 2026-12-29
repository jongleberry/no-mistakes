use super::CheckResults;

pub(super) fn blocking_count(results: &CheckResults) -> usize {
    let baseline_failures = results
        .baseline_ratchet
        .as_ref()
        .map(|report| report.new.len() + report.stale.len())
        .unwrap_or_default();
    results.react.len()
        + results.queues.len()
        + results.rules.len()
        + results.integration.len()
        + results.codebase.len()
        + baseline_failures
}

pub(super) fn has_baseline_output(results: &CheckResults) -> bool {
    results.baseline_ratchet.as_ref().is_some_and(|report| {
        report.baseline_updated
            || !report.growth.is_empty()
            || !report.new.is_empty()
            || !report.stale.is_empty()
    })
}
