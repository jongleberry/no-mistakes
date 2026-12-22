use super::test_plan_filter::TestPlanFilterEntry;
use super::types::SwiftXcodeDiagnostic;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts, SwiftTargetFacts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

type MethodKey = (String, String, Option<String>);
type TopLevelKey = (String, Option<String>);

pub(crate) fn validate_target_filters(facts: &mut SwiftFactMap) {
    let mut added = false;
    for package in &mut facts.packages {
        let Some(origin) = package.xcode.as_mut() else {
            continue;
        };
        for binding in &mut origin.bindings {
            for (target_name, filter) in &mut binding.target_filters {
                if !filter.is_active() {
                    continue;
                }
                let Some(target) = package.targets.get(target_name) else {
                    continue;
                };
                let (classes, methods, top_level) = collect_target_tests(target, &facts.files);
                let plan_path = filter.plan_path.clone();
                if let Some(selected) = filter.selected.as_ref() {
                    let unmatched: Vec<String> = selected
                        .iter()
                        .filter(|e| !entry_matches(e, &classes, &methods, &top_level))
                        .map(format_entry)
                        .collect();
                    if !unmatched.is_empty() {
                        for entry in unmatched {
                            facts.xcode_diagnostics.push(SwiftXcodeDiagnostic {
                                path: plan_path.clone(),
                                message: format!(
                                    "`.xctestplan` `selectedTests` entry `{entry}` matches no known test in target `{target_name}`; keeping tests selected"
                                ),
                            });
                        }
                        filter.selected = None;
                        added = true;
                    }
                }
                let unmatched_skipped: Vec<TestPlanFilterEntry> = filter
                    .skipped
                    .iter()
                    .filter(|e| !entry_matches(e, &classes, &methods, &top_level))
                    .cloned()
                    .collect();
                for entry in unmatched_skipped {
                    filter.skipped.remove(&entry);
                    facts.xcode_diagnostics.push(SwiftXcodeDiagnostic {
                        path: plan_path.clone(),
                        message: format!(
                            "`.xctestplan` `skippedTests` entry `{}` matches no known test in target `{target_name}`; keeping tests selected",
                            format_entry(&entry)
                        ),
                    });
                    added = true;
                }
            }
        }
    }
    if added {
        facts.xcode_diagnostics.sort();
        facts.xcode_diagnostics.dedup();
    }
}

fn collect_target_tests(
    target: &SwiftTargetFacts,
    files: &BTreeMap<PathBuf, SwiftFileFacts>,
) -> (BTreeSet<String>, BTreeSet<MethodKey>, BTreeSet<TopLevelKey>) {
    let mut classes = BTreeSet::new();
    let mut methods = BTreeSet::new();
    let mut top_level = BTreeSet::new();
    for path in &target.members {
        let Some(file) = files.get(path) else {
            continue;
        };
        for c in &file.test_classes {
            if !c.ends_with('(') {
                classes.insert(c.clone());
            }
        }
        for m in &file.test_methods {
            if m.owner.is_empty() {
                top_level.insert((m.name.clone(), m.params.clone()));
            } else {
                methods.insert((m.owner.clone(), m.name.clone(), m.params.clone()));
            }
        }
    }
    (classes, methods, top_level)
}

fn entry_matches(
    entry: &TestPlanFilterEntry,
    classes: &BTreeSet<String>,
    methods: &BTreeSet<MethodKey>,
    top_level: &BTreeSet<TopLevelKey>,
) -> bool {
    match entry {
        TestPlanFilterEntry::Class(c) => classes.contains(c),
        TestPlanFilterEntry::Method {
            class,
            base_name,
            params,
        } => methods.contains(&(class.clone(), base_name.clone(), params.clone())),
        TestPlanFilterEntry::TopLevelFunction { base_name, params } => {
            top_level.contains(&(base_name.clone(), params.clone()))
        }
    }
}

fn format_entry(entry: &TestPlanFilterEntry) -> String {
    match entry {
        TestPlanFilterEntry::Class(c) => c.clone(),
        TestPlanFilterEntry::Method {
            class,
            base_name,
            params,
        } => format!("{class}/{base_name}({})", params.as_deref().unwrap_or("")),
        TestPlanFilterEntry::TopLevelFunction { base_name, params } => {
            format!("{base_name}({})", params.as_deref().unwrap_or(""))
        }
    }
}
