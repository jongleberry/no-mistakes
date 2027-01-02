use super::{
    compile_ordered_patterns, ignored_changed_test, matches_ordered,
    structured_trigger_skips_changed_test, DependencyTriggers,
};
use crate::task_inputs::TaskInputView;
use anyhow::Result;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::NamedFullSuiteTrigger;
use no_mistakes_core::tests::plan::relative_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn apply_named_triggers<'a>(
    root: &Path,
    sources: &SourceStore,
    triggers: impl Iterator<Item = &'a NamedFullSuiteTrigger>,
    changed_files: &[PathBuf],
    discovered_test_files: &HashSet<PathBuf>,
    ignored_sets: &[HashSet<PathBuf>],
    result: &mut DependencyTriggers,
) -> Result<Option<(String, PathBuf)>> {
    let mut legacy_match = None;
    let cache = TaskInputView::new(root, sources).for_triggers();
    for trigger in triggers {
        let compiled_patterns = if trigger.paths.is_empty() {
            Vec::new()
        } else {
            compile_ordered_patterns(&trigger.paths)?
        };
        let compiled_tests = if trigger.tests.is_empty() {
            Vec::new()
        } else {
            compile_ordered_patterns(&trigger.tests)?
        };
        let mut matched_tests: Option<Vec<PathBuf>> = None;
        let compiled_task_inputs = (!trigger.task_inputs.is_empty() && !changed_files.is_empty())
            .then(|| {
                let compiled = cache.compile(&trigger.task_inputs);
                result.warnings.extend(compiled.warnings().iter().cloned());
                compiled
            });
        let aliases = super::linked_patterns(
            sources,
            &compiled_patterns,
            compiled_task_inputs.as_ref(),
            &trigger.name,
            &mut result.warnings,
        );
        let structured = !trigger.targets.is_empty() || !trigger.tests.is_empty();
        for changed in changed_files {
            let rel = relative_path(root, changed);
            let matched = super::matches_change(&aliases, changed, &rel, |rel| {
                (!compiled_patterns.is_empty() && matches_ordered(&compiled_patterns, rel))
                    || compiled_task_inputs
                        .as_ref()
                        .is_some_and(|compiled| compiled.matches(rel))
            });
            if !matched {
                continue;
            }
            if !structured {
                if ignored_changed_test(changed, ignored_sets) {
                    continue;
                }
                legacy_match.get_or_insert_with(|| {
                    (
                        format!("{} trigger changed: {}", trigger.name, rel),
                        changed.clone(),
                    )
                });
            } else {
                if structured_trigger_skips_changed_test(
                    changed,
                    discovered_test_files,
                    ignored_sets,
                    trigger.include_changed_tests,
                ) {
                    continue;
                }
                if !trigger.targets.is_empty() {
                    result
                        .targeted
                        .entry(changed.clone())
                        .or_default()
                        .extend(trigger.targets.iter().cloned());
                }
                if !compiled_tests.is_empty() {
                    let tests = matched_tests.get_or_insert_with(|| {
                        discovered_test_files
                            .iter()
                            .filter(|test_path| {
                                matches_ordered(&compiled_tests, &relative_path(root, test_path))
                            })
                            .cloned()
                            .collect()
                    });
                    if !tests.is_empty() {
                        result
                            .targeted_tests
                            .entry(changed.clone())
                            .or_default()
                            .extend(tests.iter().cloned());
                    }
                }
            }
        }
    }
    Ok(legacy_match)
}

#[cfg(test)]
#[path = "dep_triggers_named_tests.rs"]
mod tests;
