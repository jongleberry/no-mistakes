use super::{coverage_paths::CoveragePath, workflow_filters::CiFilter, CoverageUnit, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

/// `advice` ends the message; it is empty when the filter itself misses the path.
pub(super) fn missed_path(
    filters: &[&CiFilter],
    unit: &CoverageUnit,
    path: CoveragePath,
    advice: &str,
) -> RuleFinding {
    let filter_list = filters
        .iter()
        .map(|filter| format!("{}:{}", filter.workflow, filter.name))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    let ending = if advice.is_empty() {
        "; add the path to one of these filters, or map the project to its own filter in `projectFilters`"
    } else {
        advice
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: filters[0].workflow.clone(),
        line: 1,
        message: format!(
            "{}: Vitest project `{}` {}{} is not covered by CI path filters: {filter_list}{ending}",
            path.rel,
            unit.project,
            unit.source.label(),
            if path.synthetic {
                " glob witness path"
            } else {
                " path"
            }
        ),
        import: None,
        target: Some(path.rel),
    }
}
