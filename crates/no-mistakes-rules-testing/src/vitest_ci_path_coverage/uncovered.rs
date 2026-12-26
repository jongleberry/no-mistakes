use super::{
    coverage_paths::CoveragePath,
    findings::missed_path,
    globs::selected_by_paths_filter,
    workflow_filters::{CiFilter, InvalidTriggerGlob, UnknownCaller},
    CoverageUnit, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

/// Findings for paths that no mapped filter covers.
#[derive(Default)]
pub(super) struct Uncovered {
    paths: Vec<RuleFinding>,
    /// One finding per project, workflow and filter, however many paths it has.
    unanalyzable: BTreeMap<(String, String, String), RuleFinding>,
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
        let mut known = Vec::new();
        let mut has_invalid_glob = false;
        for filter in &selecting {
            let key = (
                unit.project.clone(),
                filter.workflow.clone(),
                filter.name.clone(),
            );
            if let Some(invalid) = filter.invalid_trigger_glob() {
                has_invalid_glob = true;
                self.unanalyzable
                    .entry(key)
                    .or_insert_with(|| invalid_trigger_glob(filter, unit, invalid));
                continue;
            }
            let Some(caller) = filter.unknown_caller() else {
                known.push(*filter);
                continue;
            };
            self.unanalyzable
                .entry(key)
                .or_insert_with(|| unknown_caller(filter, unit, caller));
        }
        if !has_invalid_glob && !known.is_empty() {
            self.paths
                .push(missed_path(matched, unit, path, &trigger_advice(&known)));
        }
    }

    pub(super) fn into_parts(self) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
        (self.paths, self.unanalyzable.into_values().collect())
    }
}

fn invalid_trigger_glob(
    filter: &CiFilter,
    unit: &CoverageUnit,
    invalid: &InvalidTriggerGlob,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: filter.workflow.clone(),
        line: 1,
        message: format!(
            "Vitest project `{}`: filter `{}` depends on `{}` in {} whose glob pattern could not be compiled ({}), so its coverage cannot be checked; fix the invalid glob pattern",
            unit.project, filter.name, invalid.option, invalid.workflow, invalid.error
        ),
        import: None,
        target: Some(filter.name.clone()),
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
