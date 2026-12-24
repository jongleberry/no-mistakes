/// What a step's interpreter command loads: the script and, for node, tsx,
/// ts-node and deno, the value of each module flag that is a path. The flags
/// are the ones process launches read, so a flag's value is not taken for the
/// script (except Ruby's `-r`). `is_file` looks in the step's working directory.
fn interpreter_targets<'a>(
    words: &'a [String],
    is_file: &dyn Fn(&str) -> bool,
) -> (Option<&'a str>, Vec<&'a str>) {
    use crate::codebase::ts_process_spawn::looks_like_file_path;
    use no_mistakes_ts_facts::runtime_flags as flags;
    let none = (None, Vec::new());
    let Some(interpreter) = words.first().map(String::as_str) else {
        return none;
    };
    let Some((value_flags, stops, code_letters)) = reading(interpreter) else {
        return none;
    };
    let is_node = matches!(interpreter, "node" | "tsx" | "ts-node");
    let is_shell = matches!(interpreter, "bash" | "sh" | "zsh");
    let mut operands = &words[1..];
    if interpreter == "deno" {
        if operands.first().map(String::as_str) != Some("run") {
            return none;
        }
        operands = &operands[1..];
    }
    if operands.first().is_some_and(|first| stops.contains(&first.as_str())) {
        return none;
    }
    // Ruby's `-r` value stays the first file it loads.
    let takes_value = |flag: &str, next: Option<&str>| {
        (value_flags.contains(&flag) && !(interpreter == "ruby" && flag == "-r"))
            || (interpreter == "deno" && next.is_some_and(|n| flags::is_deno_env_file(flag, n)))
    };
    let mut preloads = Vec::new();
    let (mut index, mut after_flag, mut code) = (0, false, false);
    while let Some(word) = operands.get(index).map(String::as_str) {
        index += 1;
        if word == "--" {
            return (operands.get(index).map(String::as_str), preloads);
        }
        if is_node && flags::evaluates_code(word) {
            break;
        }
        let module = if takes_value(word, operands.get(index).map(String::as_str)) {
            after_flag = false;
            index += 1;
            operands.get(index - 1).map(|value| (word, value.as_str()))
        } else if word.starts_with('-') || (is_shell && word.starts_with('+')) {
            after_flag = !word.contains('=');
            code |= !word.starts_with("--") && word.contains(code_letters);
            code |= is_shell && flags::shell_evaluates_code(word);
            word.split_once('=')
        } else if after_flag && !code && !looks_like_file_path(word) && !is_file(word) {
            // The value of a flag the list does not know, as in a launch.
            after_flag = false;
            None
        } else {
            return (Some(word), preloads);
        };
        preloads.extend(module.and_then(|(flag, value)| loaded_file(interpreter, flag, value)));
    }
    (None, preloads)
}

/// An interpreter's value flags, the first flags after which no script
/// follows, and the short letters that turn the next word into code.
type Reading = (
    &'static [&'static str],
    &'static [&'static str],
    &'static [char],
);

fn reading(interpreter: &str) -> Option<Reading> {
    use no_mistakes_ts_facts::runtime_flags as flags;
    Some(match interpreter {
        "node" => (flags::NODE_VAL_FLAGS, &["-c"], &[]),
        "tsx" => (flags::TSX_VAL_FLAGS, &["-c"], &[]),
        "ts-node" => (flags::TS_NODE_VAL_FLAGS, &["-c"], &[]),
        "bash" | "sh" | "zsh" => (flags::SHELL_VAL_FLAGS, &["-c", "--command"], &['c']),
        "python" | "python3" => (flags::PYTHON_VAL_FLAGS, &["-c", "-m"], &['c', 'm']),
        "ruby" => (flags::RUBY_VAL_FLAGS, RUBY_STOPS, &['e']),
        "deno" => (flags::DENO_VAL_FLAGS, &[], &[]),
        _ => return None,
    })
}

const RUBY_STOPS: &[&str] = &[
    "-c",
    "-e",
    "-m",
    "-r",
    "--require",
    "--loader",
    "--import",
    "--config",
];

/// The file a module flag's value names, which the interpreter runs too.
fn loaded_file<'a>(interpreter: &str, flag: &str, value: &'a str) -> Option<&'a str> {
    use crate::codebase::ts_process_spawn::looks_like_file_path;
    use no_mistakes_ts_facts::runtime_flags as flags;
    let loads = match interpreter {
        "node" | "tsx" | "ts-node" => {
            flags::MODULE_FLAGS.contains(&flag) && is_path_module(value)
        }
        "deno" => flags::DENO_MODULE_FLAGS.contains(&flag) && looks_like_file_path(value),
        _ => false,
    };
    loads.then_some(value)
}

/// Node reads a module flag's value as a module name, so only a path is a file.
fn is_path_module(value: &str) -> bool {
    ["./", "../", "/"]
        .iter()
        .any(|start| value.starts_with(start))
}

fn package_script_command(words: &[String]) -> Option<&str> {
    match words.first()?.as_str() {
        "npm" if matches!(words.get(1).map(String::as_str), Some("run" | "run-script")) => {
            words.get(2).map(String::as_str)
        }
        "npm" if words.get(1).map(String::as_str) == Some("test") => Some("test"),
        "pnpm" if words.get(1).map(String::as_str) == Some("run") => {
            words.get(2).map(String::as_str)
        }
        "pnpm" => words.get(1).map(String::as_str),
        "yarn" if words.get(1).map(String::as_str) == Some("run") => {
            words.get(2).map(String::as_str)
        }
        "yarn" => words.get(1).map(String::as_str),
        _ => None,
    }
}

/// Takes `pnpm -C <dir>` and `yarn --cwd <dir>` off a command and returns the
/// folder they name: `None` inside when it cannot be read.
fn package_manager_folder(words: &mut Vec<String>) -> Option<Option<String>> {
    let flags: &[&str] = match words.first()?.as_str() {
        "pnpm" => &["-C", "--dir"],
        "yarn" => &["--cwd"],
        _ => return None,
    };
    let mut folder = None;
    while let Some(word) = words.get(1) {
        let (value, used) = match word.split_once('=') {
            Some((flag, value)) if flags.contains(&flag) => (Some(value.to_string()), 1),
            _ if flags.contains(&word.as_str()) => (words.get(2).cloned(), 2),
            _ => break,
        };
        folder = Some(value.filter(|value| is_static_path_token(value)));
        words.drain(1..(1 + used).min(words.len()));
    }
    folder
}

/// Where a package manager's command runs, or `None` when its folder flag
/// names none inside the repository.
fn command_folder(words: &mut Vec<String>, from: &Path, root: &Path) -> Option<PathBuf> {
    let Some(folder) = package_manager_folder(words) else {
        return Some(from.to_path_buf());
    };
    let folder = crate::codebase::ts_resolver::normalize_path(&from.join(folder?));
    folder.starts_with(root).then_some(folder)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_workflow_command_targets_tests.rs"]
mod edge_workflow_command_targets_tests;
