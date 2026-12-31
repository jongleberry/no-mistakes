use super::{
    BTreeMap, BTreeSet, CategoryMatches, ChangesInput, ChangesReport, Confidence, DiscoveredTests,
    ImpactReason, Path, PreparedTestPlanRequest, SelectedTest, TestFramework, TestPlan, ValueEnum,
    Warning,
};
use no_mistakes_core::tests::configured_plan::finalize::attach_command_warnings;
pub fn apply(
    prepared: &PreparedTestPlanRequest,
    input: &ChangesInput,
    framework: Option<TestFramework>,
    discovered: DiscoveredTests,
    plan: &mut TestPlan,
) {
    let mut selection = Selection {
        prepared,
        input,
        plan,
        discovered: &discovered,
        selected: BTreeMap::new(),
        full_suite_fallback: false,
    };
    let check_unplanned =
        no_mistakes_core::perf_trace::trace("tests_plan.select", || match &input.report {
            Ok(report) => {
                selection.apply_categories(report, framework);
                !report.changed_files.is_empty() && !selection.full_suite_fallback
            }
            Err(reason) => {
                selection.fallback(reason.clone(), None);
                false
            }
        });
    if check_unplanned {
        if let Some(reason) =
            super::unplanned_changed_file_reason(prepared, framework, &discovered, selection.plan)
        {
            no_mistakes_core::perf_trace::trace("tests_plan.select", || {
                selection.fallback(reason, None)
            });
        }
    }
    no_mistakes_core::perf_trace::trace("tests_plan.select", || selection.finish());
}
struct Selection<'a> {
    prepared: &'a PreparedTestPlanRequest,
    input: &'a ChangesInput,
    plan: &'a mut TestPlan,
    discovered: &'a DiscoveredTests,
    selected: BTreeMap<String, SelectedTest>,
    full_suite_fallback: bool,
}
impl Selection<'_> {
    fn apply_categories(&mut self, report: &ChangesReport, framework: Option<TestFramework>) {
        let frameworks = framework
            .as_ref()
            .map_or(TestFramework::value_variants(), std::slice::from_ref);
        for (name, changes) in &report.categories {
            let ids = [&changes.changed, &changes.added, &changes.removed]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect::<BTreeSet<_>>();
            if ids.is_empty() {
                continue;
            }
            let category = &self.prepared.config.changes.categories[name];
            let attributes = self
                .input
                .fixture_reads()
                .map(|i| (i.as_ref(), &changes.attribute_paths));
            match CategoryMatches::find(self.prepared, self.discovered, name, &ids, attributes) {
                Ok(matched) => {
                    for (path, ids) in matched.tests {
                        self.select(
                            path,
                            ids.into_iter().map(|id| format!("changes:{name}:{id}")),
                            None,
                        );
                    }
                    if matched.unmatched.is_empty() {
                        continue;
                    }
                    let reason = format!(
                        "Unmatched IDs in changes category `{name}`: {}",
                        matched.unmatched.join(", ")
                    );
                    match super::matching::fallback_targets(
                        self.prepared,
                        frameworks,
                        category,
                        self.discovered,
                    ) {
                        Ok(targets) => self.fallback(reason, targets.as_ref()),
                        Err(error) => self.fallback(format!("{reason}. {error}"), None),
                    }
                }
                Err(error) => self.fallback(error, None),
            }
        }
    }
    fn select(
        &mut self,
        path: &Path,
        via: impl IntoIterator<Item = String>,
        targets: Option<&super::matching::RunnerTargets>,
    ) {
        let test_file = super::relative_path(&self.prepared.root, path);
        let targets_for_test = self
            .discovered
            .targets_by_path
            .get(path)
            .into_iter()
            .flatten()
            .filter(|target| {
                targets.is_none_or(|map| {
                    target.project.as_deref().is_some_and(|name| {
                        map.get(target.runner.as_str())
                            .is_some_and(|names| names.contains(name))
                    })
                })
            })
            .cloned()
            .collect::<Vec<_>>();
        if targets.is_some() && targets_for_test.is_empty() {
            return;
        }
        let reasons = via
            .into_iter()
            .map(|cause| {
                ImpactReason::new(
                    self.input.file.clone(),
                    vec![self.input.file.clone(), test_file.clone()],
                    vec![cause],
                    Vec::new(),
                )
            })
            .collect();
        let next = SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: test_file.clone(),
            confidence: Confidence::High,
            reasons,
            targets: targets_for_test,
        };
        self.selected
            .entry(test_file)
            .and_modify(|test| super::merge_selected(test, &next))
            .or_insert(next);
    }
    fn fallback(&mut self, reason: String, targets: Option<&super::matching::RunnerTargets>) {
        self.full_suite_fallback |= targets.is_none();
        let scope = targets.map_or("the full discovered suite", |_| "configured runner targets");
        let warning = format!("{reason}. Selected {scope}.");
        self.plan.warnings.push(Warning {
            r#type: "changes-fallback".into(),
            message: warning,
            file: self.input.file.clone(),
            line: None,
        });
        self.plan.fallback_triggered = true;
        match &mut self.plan.fallback_reason {
            Some(existing) => existing.push_str(&format!("; {reason}")),
            None => self.plan.fallback_reason = Some(reason),
        }
        for path in &self.discovered.tests {
            self.select(path, ["changes-fallback".into()], targets);
        }
    }
    fn finish(self) {
        if self.selected.is_empty() {
            return;
        }
        let selected = self.selected.keys().cloned().collect();
        let mut tests: BTreeMap<_, _> = std::mem::take(&mut self.plan.selected_tests)
            .into_iter()
            .map(|test| (test.test_file.clone(), test))
            .collect();
        for (path, mut test) in self.selected {
            test.targets.sort();
            test.targets.dedup();
            tests
                .entry(path)
                .and_modify(|old| super::merge_selected(old, &test))
                .or_insert(test);
        }
        self.plan.selected_tests = tests.into_values().collect();
        attach_command_warnings(self.plan, &self.prepared.root, self.discovered);
        let (root, selected_tests) = (&self.prepared.root, &self.plan.selected_tests);
        let remaining = self.discovered.tests.iter().filter(|p| {
            selected_tests
                .binary_search_by(|t| t.test_file.cmp(&super::relative_path(root, p)))
                .is_err()
        });
        self.plan.groups.push(super::TestPlanGroupResult {
            truncation: None,
            r#type: "changes".into(),
            selected,
            remaining: remaining.count(),
            limit: None,
        });
    }
}
