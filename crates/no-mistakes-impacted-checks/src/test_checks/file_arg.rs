use no_mistakes_invocation::RepoPath;
use std::path::Path;

/// Split a trailing file-selector argument away from shared runner flags.
pub fn split_runner_file_arg(
    runner: &str,
    runner_args: &[String],
    test_file: &str,
) -> (Vec<String>, Option<String>) {
    let mut args = runner_args.to_vec();
    if matches!(runner, "dotnet" | "swift" | "cargo" | "java" | "kotlin") {
        return (args, None);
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

fn last_arg_selects_test_file(last: &str, test_file: &str) -> bool {
    let file = RepoPath::slash_portable_display(Path::new(test_file));
    if last == file || last == regex_escape(&file) {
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

fn regex_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(
            ch,
            '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$'
        ) {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}
