use super::{
    coverage_paths::CoveragePath,
    findings::missed_path,
    globs::selected_by_paths_filter,
    workflow_filters::{CiFilter, UnknownCaller},
    CoverageUnit, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

/// Findings for paths that no mapped filter covers.
#[derive(Default)]
pub(super) struct Uncovered {
    paths: Vec<RuleFinding>,
    /// One finding per project, workflow and filter, however many paths it has.
    unknown_callers: BTreeMap<(String, String, String), RuleFinding>,
}

impl Uncovered {
    pub(super) fn report(
        &mut self,
        matched: &[&CiFilter],
        unit: &CoverageUnit,
        path: CoveragePath,
    ) {
        let selecting = matched
            .iter()
            .copied()
            .filter(|filter| {
                selected_by_paths_filter(&filter.compiled, filter.quantifier, &path.rel)
            })
            .collect::<Vec<_>>();
        if selecting.is_empty() {
            self.paths.push(missed_path(matched, unit, path, ""));
            return;
        }
        let mut unknown = false;
        for filter in &selecting {
            let Some(caller) = filter.unknown_caller() else {
                continue;
            };
            unknown = true;
            let key = (
                unit.project.clone(),
                filter.workflow.clone(),
                filter.name.clone(),
            );
            self.unknown_callers
                .entry(key)
                .or_insert_with(|| unknown_caller(filter, unit, caller));
        }
        if !unknown {
            self.paths.push(missed_path(
                matched,
                unit,
                path,
                &trigger_advice(&selecting),
            ));
        }
    }

    pub(super) fn into_findings(self) -> impl Iterator<Item = RuleFinding> {
        self.paths
            .into_iter()
            .chain(self.unknown_callers.into_values())
    }
}

fn trigger_advice(selecting: &[&CiFilter]) -> String {
    let fixes = selecting
        .iter()
        .flat_map(|filter| filter.trigger_fixes())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", or ");
    format!("; a filter selects the path, but its workflow does not start for it: {fixes}")
}

fn unknown_caller(filter: &CiFilter, unit: &CoverageUnit, caller: &UnknownCaller) -> RuleFinding {
    let reason = match caller {
        UnknownCaller::Uncalled(workflow) if *workflow == filter.workflow => {
            "that no workflow calls with `./` or `$/`".to_string()
        }
        UnknownCaller::Uncalled(workflow) => {
            format!("called through {workflow}, which no workflow calls with `./` or `$/`")
        }
        UnknownCaller::Cycle => "whose callers only call each other".to_string(),
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: filter.workflow.clone(),
        line: 1,
        message: format!(
            "Vitest project `{}`: filter `{}` is in a reusable workflow {reason}, so its coverage cannot be checked; call it from a workflow with a `pull_request` event, or remove the filter",
            unit.project, filter.name
        ),
        import: None,
        target: Some(filter.name.clone()),
    }
}
