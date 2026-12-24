/// What a step's interpreter command loads: the script and, for node, tsx and
/// ts-node, the value of each module flag that is a path. The flags are the
/// ones process launches read, so a flag's value is never the script.
fn interpreter_targets(words: &[String]) -> (Option<&str>, Vec<&str>) {
    use no_mistakes_ts_facts::runtime_flags as flags;
    let none = (None, Vec::new());
    let Some(interpreter) = words.first().map(String::as_str) else {
        return none;
    };
    let value_flags = match interpreter {
        "node" => flags::NODE_VAL_FLAGS,
        "tsx" => flags::TSX_VAL_FLAGS,
        "ts-node" => flags::TS_NODE_VAL_FLAGS,
        "bash" | "sh" | "zsh" => flags::SHELL_VAL_FLAGS,
        "python" | "python3" => flags::PYTHON_VAL_FLAGS,
        "ruby" => flags::RUBY_VAL_FLAGS,
        "deno" => &[],
        _ => return none,
    };
    let is_node = matches!(interpreter, "node" | "tsx" | "ts-node");
    let mut operands = &words[1..];
    if interpreter == "deno" {
        if operands.first().map(String::as_str) != Some("run") {
            return none;
        }
        operands = &operands[1..];
    }
    // Ruby's `-r` value stays the first file it loads.
    let takes_value =
        |flag: &str| value_flags.contains(&flag) && !(interpreter == "ruby" && flag == "-r");
    let runs_no_script = operands.first().is_some_and(|first| {
        matches!(first.as_str(), "-c" | "-e" | "-m")
            || (!is_node
                && matches!(
                    first.as_str(),
                    "-r" | "--require" | "--loader" | "--import" | "--config"
                ))
    });
    if runs_no_script {
        return none;
    }
    let mut preloads = Vec::new();
    let mut index = 0;
    while let Some(word) = operands.get(index).map(String::as_str) {
        index += 1;
        if word == "--" {
            return (operands.get(index).map(String::as_str), preloads);
        }
        if is_node && flags::evaluates_code(word) {
            break;
        }
        let module = if takes_value(word) {
            index += 1;
            operands.get(index - 1).map(|value| (word, value.as_str()))
        } else if word.starts_with('-') {
            word.split_once('=')
        } else {
            return (Some(word), preloads);
        };
        preloads.extend(module.and_then(|(flag, value)| {
            (is_node && flags::MODULE_FLAGS.contains(&flag) && is_path_module(value))
                .then_some(value)
        }));
    }
    (None, preloads)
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
