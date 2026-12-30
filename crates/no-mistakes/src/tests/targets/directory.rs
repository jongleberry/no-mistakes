use no_mistakes::codebase::test_discovery::TestExecutionTarget;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeMap;
use std::path::Path;

/// Keep discovery, ownership and impact reasons repository-relative. Only
/// execution argv and grouped file selectors belong to the runner's directory.
#[doc(hidden)]
pub fn apply_directory(
    root: &Path,
    targets: &mut [TestExecutionTarget],
    directories: &BTreeMap<String, String>,
) {
    if directories.is_empty() {
        return;
    }
    for target in targets {
        if target.runner != "vitest" {
            continue;
        }
        let Some(config) = target.config.as_mut() else {
            continue;
        };
        let Some((key, cwd)) = configured_directory(root, config, directories) else {
            continue;
        };
        target.cwd = Some(cwd.clone());
        *config = relative(cwd, &key);
        // Vitest emits --config/--workspace first and the file selector last.
        target.runner_args[1].clone_from(config);
        if let Some(file) = target.runner_args.last_mut() {
            *file = relative(cwd, file);
        }
    }
}

pub(crate) fn configured_directory<'a>(
    root: &Path,
    config: &str,
    directories: &'a BTreeMap<String, String>,
) -> Option<(String, &'a String)> {
    let key = RepoPath::relative_os_display(
        root,
        &RepoPath::resolve_native_path(root, Path::new(config)),
    );
    directories.get(&key).map(|cwd| (key, cwd))
}

pub(crate) fn relative(cwd: &str, path: &str) -> String {
    let mut base = cwd.split('/').filter(|part| *part != ".");
    let mut file = path.split('/').peekable();
    for part in base.by_ref() {
        if file.next_if_eq(&part).is_none() {
            return std::iter::once("..")
                .chain(base.map(|_| ".."))
                .chain(file)
                .collect::<Vec<_>>()
                .join("/");
        }
    }
    file.collect::<Vec<_>>().join("/")
}

pub(in crate::tests) fn apply_plan(
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    plan: &mut crate::tests::TestPlan,
) {
    let directories = &prepared.config.tests.vitest.working_directories;
    if !directories.is_empty() {
        for test in &mut plan.selected_tests {
            apply_directory(&prepared.root, &mut test.targets, directories);
        }
    }
}
