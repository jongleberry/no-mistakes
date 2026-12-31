//! Replay only search locations reached by an active Babel transform. The live
//! inventory cannot contain deleted root files or a removed manifest key.
use super::{relative_path, PathBuf, TestFramework};
use crate::integration_tests::test_config::jest::babel::lookup::{RC, ROOT};
use crate::tests::{plan::import_deletions, prepared_plan::PreparedTestPlanRequest};
use std::collections::BTreeMap;

type Key = (PathBuf, String, Option<String>);

pub(super) fn replay(
    prepared: &PreparedTestPlanRequest,
    changed: &[PathBuf],
) -> BTreeMap<Key, Vec<String>> {
    let mut removed = import_deletions(prepared);
    removed.extend(
        changed
            .iter()
            .filter(|p| p.ends_with("package.json"))
            .cloned(),
    );
    removed.sort();
    removed.dedup();
    let mut by_test = BTreeMap::<Key, Vec<String>>::new();
    for path in removed {
        let Some(dir) = path.parent() else { continue };
        let root = ROOT.iter().any(|name| path.ends_with(name));
        let relative = RC.iter().any(|name| path.ends_with(name))
            || (path.ends_with("package.json") && prepared.previous_babel_key(&path));
        if !root && !relative {
            continue;
        }
        for project in prepared
            .setup_projects(TestFramework::Jest)
            .unwrap_or_default()
        {
            let (Some(jest), Some(command)) = (&project.jest, project.command_config()) else {
                continue;
            };
            for (test, inputs) in &jest.transform_inputs {
                let dirs = if root {
                    &inputs.roots
                } else {
                    &inputs.relative
                };
                if dirs.iter().any(|d| d == dir) {
                    let key = (
                        test.clone(),
                        command.to_owned(),
                        project.runner_project_arg.clone(),
                    );
                    by_test
                        .entry(key)
                        .or_default()
                        .push(relative_path(&prepared.root, &path));
                }
            }
        }
    }
    by_test
}
