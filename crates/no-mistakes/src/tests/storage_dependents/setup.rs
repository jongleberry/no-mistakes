use super::{plan, Confidence, ImpactReason, Path, PathBuf, SelectedTest, TestFileFilter};
use crate::tests::{configured_plan, Warning};
use std::collections::HashSet;

pub(super) fn select(
    root: &Path,
    index: &configured_plan::ProjectConsumers<'_>,
    filter: &TestFileFilter,
    (selected, warnings, include): &mut super::Output<'_>,
    requested: &HashSet<PathBuf>,
) {
    let mut files = requested.iter().collect::<Vec<_>>();
    files.sort();
    for file in files {
        let mut added = false;
        for test in configured_plan::setup_consumers(index, file) {
            if test == file || !filter.is_match(root, test) {
                continue;
            }
            let changed_file = plan::relative_path(root, file);
            if selected.get(test).is_some_and(|selection| {
                selection
                    .reasons
                    .iter()
                    .any(|reason| reason.changed_file == changed_file)
            }) {
                continue;
            }
            let test_file = plan::relative_path(root, test);
            if include.is_some_and(|matcher| !matcher.is_empty() && !matcher.is_match(&test_file)) {
                continue;
            }
            let reason = ImpactReason {
                path: vec![changed_file.clone(), test_file.clone()],
                changed_file,
                via: vec!["possible-playwright-project-dependency".into()],
                via_details: vec![None],
            };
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
            added = true;
        }
        if added {
            warnings.push(Warning {
                r#type: "playwright-project-dependency-unresolved".into(),
                message: "Could not resolve a Playwright project name or dependencies statically. Selected possible consumers at low confidence.".into(),
                file: plan::relative_path(root, file),
                line: None,
            });
        }
    }
}
