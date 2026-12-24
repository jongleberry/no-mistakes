use super::{coverage_paths::CoveragePath, workflow_filters::CiFilter, CoverageUnit, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

/// A gap in the path filters. `listing` holds the filters whose globs do select
/// the path, so that only the triggers of their workflows leave it out.
pub(super) fn missed_path(
    filters: &[&CiFilter],
    listing: &[&CiFilter],
    unit: &CoverageUnit,
    path: CoveragePath,
) -> RuleFinding {
    let filter_list = filters
        .iter()
        .map(|filter| format!("{}:{}", filter.workflow, filter.name))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: filters[0].workflow.clone(),
        line: 1,
        message: format!(
            "{}: Vitest project `{}` {}{} is not covered by CI path filters: {filter_list}{}",
            path.rel,
            unit.project,
            unit.source.label(),
            if path.synthetic {
                " glob witness path"
            } else {
                " path"
            },
            trigger_advice(listing)
        ),
        import: None,
        target: Some(path.rel),
    }
}

fn trigger_advice(listing: &[&CiFilter]) -> String {
    if listing.is_empty() {
        return String::new();
    }
    let keys: BTreeSet<_> = listing
        .iter()
        .flat_map(|filter| filter.trigger_keys())
        .collect();
    let fix = if keys.is_empty() {
        "start it from `pull_request` or `push`".to_string()
    } else {
        let keys = keys.into_iter().collect::<Vec<_>>().join(", ");
        format!("change {keys}")
    };
    format!("; the filter lists it, but the workflow does not run when it changes: {fix}")
}

pub(super) fn not_called(project: &str, filter: &CiFilter) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: filter.workflow.clone(),
        line: 1,
        message: format!(
            "Vitest project `{project}` uses CI path filter `{}`, which is in a reusable workflow that no workflow with its own trigger calls, so its coverage cannot be checked; call {} from a workflow that runs on `pull_request` or `push`, or remove the filter",
            filter.name, filter.workflow
        ),
        import: None,
        target: Some(filter.name.clone()),
    }
}
