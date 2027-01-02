use no_mistakes_invocation::RepoPath;
use std::path::Path;

/// Split a file-selector argument away from shared runner flags.
pub fn split_runner_file_arg(
    runner: &str,
    runner_args: &[String],
    test_file: &str,
) -> (Vec<String>, Option<String>) {
    let mut args = runner_args.to_vec();
    if matches!(runner, "dotnet" | "swift" | "cargo" | "java" | "kotlin") {
        return (args, None);
    }
    if runner == "go" {
        let package_arg = args
            .last()
            .is_some_and(|last| last == "." || last.starts_with("./"))
            .then(|| args.pop())
            .flatten();
        return (args, package_arg);
    }
    // Group encoded selectors without interpreting the runner's syntax.
    if matches!(runner, "node" | "jest" | "bun" | "vitest" | "playwright") {
        // Older Playwright targets put the filter after the project pairs.
        let end = match args.as_slice() {
            [.., flag, _] if flag == "--project" => selector_boundary(runner, &args),
            _ => args.len(),
        };
        let selector = end.checked_sub(1).map(|index| args.remove(index));
        return (args, selector);
    }
    let file_arg = if args
        .last()
        .is_some_and(|last| last_arg_selects_test_file(last, test_file))
    {
        args.pop()
    } else {
        None
    };
    (args, file_arg)
}

// Playwright consumes every positional argument after --project as a project.
pub fn selector_boundary(runner: &str, args: &[String]) -> usize {
    if runner == "playwright" {
        if let Some(index) = args.iter().position(|arg| arg == "--project") {
            return index;
        }
    }
    args.len()
}

fn last_arg_selects_test_file(last: &str, test_file: &str) -> bool {
    let file = RepoPath::slash_portable_display(Path::new(test_file));
    if last == file {
        return true;
    }
    let last = RepoPath::slash_portable_display(Path::new(last));
    if last == file {
        return true;
    }
    let as_module = file.strip_suffix(".py").unwrap_or(&file).replace('/', ".");
    if last == as_module {
        return true;
    }
    if file.ends_with(&format!("/{last}")) {
        return true;
    }
    if let Some(dir) = file.rsplit_once('/').map(|(dir, _)| dir) {
        if last == format!("./{dir}") || last.trim_start_matches("./") == dir {
            return true;
        }
    }
    false
}
