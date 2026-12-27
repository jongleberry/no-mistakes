use super::{plan, Confidence, ImpactReason, Path, PathBuf, SelectedTest, TestFileFilter};
use crate::tests::{configured_plan, Warning};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const POSSIBLE: &str = "possible-playwright-project-dependency";

pub(super) fn select(
    root: &Path,
    index: &configured_plan::ProjectConsumers<'_>,
    filter: &TestFileFilter,
    (selected, warnings, include): &mut super::Output<'_>,
    requested: &HashSet<PathBuf>,
) {
    let mut warned = BTreeSet::new();
    let deleted: HashSet<_> = requested.iter().filter(|file| !file.is_file()).collect();
    let seeds = setup_seeds(root, requested, selected);
    for ((changed_file, file), prefix) in seeds {
        for test in configured_plan::setup_consumers(index, &file, root, deleted.contains(&file)) {
            if test == &file || !filter.is_match(root, test) {
                continue;
            }
            let test_file = plan::relative_path(root, test);
            if include.is_some_and(|matcher| !matcher.is_empty() && !matcher.is_match(&test_file)) {
                continue;
            }
            if let Some(existing) = selected.get(test).and_then(|selection| {
                selection
                    .reasons
                    .iter()
                    .find(|reason| reason.changed_file == changed_file)
            }) {
                // A deleted spec may already have been recovered by the plan.
                if existing.via.iter().any(|via| via == POSSIBLE) {
                    warned.insert(changed_file.clone());
                }
                continue;
            }
            let mut reason = prefix.clone();
            reason.path.push(test_file.clone());
            reason.via.push(POSSIBLE.into());
            reason.via_details.resize(reason.via.len(), None);
            plan::merge_selected_by_test_file(
                root,
                selected,
                &SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file,
                    confidence: Confidence::Low,
                    targets: Vec::new(),
                    reasons: vec![reason],
                },
            );
            warned.insert(changed_file.clone());
        }
    }
    for file in warned {
        warnings.push(Warning {
            r#type: "playwright-project-dependency-unresolved".into(),
            message: "Could not resolve a Playwright project name or dependencies statically. Selected possible consumers at low confidence.".into(),
            file,
            line: None,
        });
    }
}

fn setup_seeds(
    root: &Path,
    requested: &HashSet<PathBuf>,
    selected: &HashMap<PathBuf, SelectedTest>,
) -> BTreeMap<(String, PathBuf), ImpactReason> {
    // Reuse the canonical traversal before adding any inferred reasons. A
    // helper can reach multiple setups, each with its own import path.
    let mut seeds = BTreeMap::new();
    for file in requested {
        let changed = plan::relative_path(root, file);
        seeds.insert(
            (changed.clone(), file.clone()),
            ImpactReason {
                changed_file: changed.clone(),
                path: vec![changed],
                via: Vec::new(),
                via_details: Vec::new(),
            },
        );
    }
    for (path, test) in selected {
        for reason in &test.reasons {
            if !reason.via.iter().any(|via| via == "dependency")
                || reason.via.iter().any(|via| via == POSSIBLE)
            {
                continue;
            }
            let changed =
                no_mistakes_invocation::RepoPath::resolve_os_path(root, &reason.changed_file);
            if requested.contains(&changed) {
                seeds
                    .entry((reason.changed_file.clone(), path.clone()))
                    .or_insert_with(|| reason.clone());
            }
        }
    }
    seeds
}
