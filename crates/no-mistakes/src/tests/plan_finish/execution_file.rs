use super::TestExecutionTarget;

pub(super) fn group_parts(target: &TestExecutionTarget, test_file: &str) -> (Vec<String>, String) {
    let file = if target.runner == "python" {
        // Django accepts dotted test labels, not Python file paths. Its
        // selector precedes --settings, which is shared by the group.
        if target
            .base_command
            .get(2)
            .is_some_and(|runner| runner == "django")
        {
            if let Some((module, options)) = target.runner_args.split_first() {
                return (options.to_vec(), module.clone());
            }
        }
        target
            .cwd
            .as_deref()
            .and_then(|dir| test_file.strip_prefix(dir)?.strip_prefix('/'))
            .unwrap_or(test_file)
    } else {
        target
            .cwd
            .as_ref()
            .and_then(|_| target.runner_args.last().map(String::as_str))
            .unwrap_or(test_file)
    };
    let (options, mut selector) = super::split_runner_file_arg(target, file);
    (
        options,
        path(&target.runner, selector.as_mut(), file).to_owned(),
    )
}

/// Grouped non-Django test files are literal paths. Playwright's positional selector
/// escapes regex syntax, including literal backslashes, one character at a time.
pub(super) fn path<'a>(runner: &str, selector: Option<&'a mut String>, file: &'a str) -> &'a str {
    match (runner, selector) {
        ("vitest" | "jest", Some(path)) => path,
        ("playwright", Some(path)) => {
            // narrow_filters wraps colliding relative paths after escaping them.
            if path.starts_with('/') && path.ends_with('$') {
                path.pop();
                path.remove(0);
            }
            let mut escaped = false;
            path.retain(|ch| {
                escaped = !escaped && ch == '\\';
                !escaped
            });
            path
        }
        _ => file,
    }
}
