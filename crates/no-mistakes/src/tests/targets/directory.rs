use super::TestExecutionTarget;
use std::collections::BTreeMap;

/// Keep discovery, ownership and impact reasons repository-relative. Only
/// execution argv and grouped file selectors belong to the runner's directory.
pub(crate) fn apply_directory(
    targets: &mut [TestExecutionTarget],
    directories: &BTreeMap<String, String>,
) {
    for target in targets {
        if target.runner != "vitest" {
            continue;
        }
        let Some(config) = target.config.as_mut() else {
            continue;
        };
        let Some(cwd) = directories.get(config) else {
            continue;
        };
        target.cwd = Some(cwd.clone());
        *config = relative(cwd, config);
        // Vitest emits --config/--workspace first and the file selector last.
        target.runner_args[1].clone_from(config);
        if let Some(file) = target.runner_args.last_mut() {
            *file = relative(cwd, file);
        }
    }
}

fn relative(cwd: &str, path: &str) -> String {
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
