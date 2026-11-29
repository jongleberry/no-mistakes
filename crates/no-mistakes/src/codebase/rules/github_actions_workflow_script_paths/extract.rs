use crate::codebase::rules::github_actions_download_integrity::words::{self, Word};
const SHELL_VAL_FLAGS: &[&str] = &["-o", "-O", "--rcfile"];
const RUBY_VAL_FLAGS: &[&str] = &["-I", "-r", "-E"];
const PERL_VAL_FLAGS: &[&str] = &["-I", "-M", "-m"];
const PYTHON_VAL_FLAGS: &[&str] = &["-W", "-X", "--check-hash-based-pycs"];
const SHELL_INLINE_FLAGS: &[&str] = &["-c", "--command"];
const NODE_VAL_FLAGS: &[&str] = &[
    "-r",
    "--require",
    "--import",
    "--loader",
    "--env-file",
    "--env-file-if-exists",
    "--conditions",
    "-C",
    "--test-reporter",
    "--title",
];
const NODE_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print", "-c", "--check"];
const TSX_VAL_FLAGS: &[&str] = &[
    "--tsconfig",
    "-P",
    "--project",
    "--env-file",
    "-r",
    "--require",
];
const TSX_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print"];
const SUBCMD_VAL_FLAGS: &[&str] = &["--cwd", "--config", "-c", "--env-file"];
pub(super) enum ScriptArg<'a> {
    Path(&'a Word),
    DirectoryFlag(&'a Word),
}

pub(super) fn interpreter_script_arg<'a>(
    name: &str,
    words: &'a [Word],
    start: usize,
) -> Option<ScriptArg<'a>> {
    match name {
        "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh" => {
            first_script_arg(words, start, SHELL_VAL_FLAGS, SHELL_INLINE_FLAGS).map(ScriptArg::Path)
        }
        "source" | "." => words.get(start).map(ScriptArg::Path),
        "node" => {
            first_script_arg(words, start, NODE_VAL_FLAGS, NODE_INLINE_FLAGS).map(ScriptArg::Path)
        }
        "tsx" | "ts-node" => {
            first_script_arg(words, start, TSX_VAL_FLAGS, TSX_INLINE_FLAGS).map(ScriptArg::Path)
        }
        "python" | "python3" => {
            first_script_arg(words, start, PYTHON_VAL_FLAGS, &["-c", "-m"]).map(ScriptArg::Path)
        }
        "ruby" => first_script_arg(words, start, RUBY_VAL_FLAGS, &["-e"]).map(ScriptArg::Path),
        "perl" => {
            first_script_arg(words, start, PERL_VAL_FLAGS, &["-e", "-E"]).map(ScriptArg::Path)
        }
        "pwsh" => first_script_arg(
            words,
            start,
            &["-WorkingDirectory", "-ConfigurationName"],
            &["-c", "-Command"],
        )
        .map(ScriptArg::Path),
        "bun" | "deno" => unwrap_subcommand_runner(name, words, start).map(ScriptArg::Path),
        "npx" | "pnpx" | "pnpm" | "npm" | "yarn" | "uv" => {
            unwrap_package_runner(name, words, start)
        }
        _ => None,
    }
}

fn unwrap_subcommand_runner<'a>(name: &str, words: &'a [Word], start: usize) -> Option<&'a Word> {
    let mut idx = start;
    while let Some(word) = words.get(idx) {
        let text = word.text.as_str();
        if text == "--" {
            return words.get(idx + 1);
        }
        if matches!(text, "-e" | "--eval") {
            return None;
        }
        if text.starts_with('-') {
            idx += 1 + usize::from(matches!(text, "--cwd" | "--config" | "-c" | "--env-file"));
            continue;
        }
        if text == "run" || (name == "bun" && text == "x") {
            return first_script_arg(words, idx + 1, SUBCMD_VAL_FLAGS, &["-e", "--eval"]);
        }
        return Some(word);
    }
    None
}

fn unwrap_package_runner<'a>(name: &str, words: &'a [Word], start: usize) -> Option<ScriptArg<'a>> {
    let mut idx = start;
    while let Some(word) = words.get(idx) {
        let text = word.text.as_str();
        if text == "--" {
            idx += 1;
            break;
        }
        if let Some(skip) = noop_directory_flag(words, idx) {
            idx += skip;
            continue;
        }
        if directory_flag(text) {
            return Some(ScriptArg::DirectoryFlag(word));
        }
        if text.starts_with('-') {
            idx += 1 + usize::from(matches!(text, "-F" | "--filter" | "--package" | "-p"));
            continue;
        }
        if (matches!(name, "pnpm" | "npm" | "yarn") && matches!(text, "exec" | "dlx"))
            || (name == "uv" && text == "run")
        {
            idx += 1;
            continue;
        }
        break;
    }
    let next = words.get(idx)?;
    if next.text.contains('/') && !next.text.contains("://") {
        return Some(ScriptArg::Path(next));
    }
    let nested = words::basename(&next.text);
    (nested != name)
        .then(|| interpreter_script_arg(&nested, words, idx + 1))
        .flatten()
}

fn directory_flag(text: &str) -> bool {
    matches!(text, "-C" | "--dir" | "--prefix" | "--cwd")
        || text.starts_with("--dir=")
        || text.starts_with("--prefix=")
        || text.starts_with("--cwd=")
        || (text.starts_with("-C") && text.len() > 2)
}

fn noop_directory_flag(words: &[Word], idx: usize) -> Option<usize> {
    let text = words.get(idx)?.text.as_str();
    if matches!(text, "-C" | "--dir" | "--prefix" | "--cwd") {
        let value = words.get(idx + 1)?.text.as_str();
        return (value == "." || value == "./").then_some(2);
    }
    let attached = text
        .strip_prefix("--dir=")
        .or_else(|| text.strip_prefix("--prefix="))
        .or_else(|| text.strip_prefix("--cwd="))
        .or_else(|| text.strip_prefix("-C").filter(|value| !value.is_empty()))?;
    (attached == "." || attached == "./").then_some(1)
}

fn first_script_arg<'a>(
    words: &'a [Word],
    mut index: usize,
    value_flags: &[&str],
    inline_flags: &[&str],
) -> Option<&'a Word> {
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "--" {
            return words.get(index + 1);
        }
        if inline_flags.contains(&text) {
            return None;
        }
        if value_flags.contains(&text)
            || (value_flags == SHELL_VAL_FLAGS
                && super::shell_cmd::clustered_value_option(text, "oO", None))
            || (value_flags == PYTHON_VAL_FLAGS
                && super::shell_cmd::clustered_value_option(text, "WX", Some("bBdEiIOPqRsSuvx")))
            || (value_flags == RUBY_VAL_FLAGS
                && super::shell_cmd::clustered_value_option(text, "IrE", Some("acdlpsvwWy")))
            || (value_flags == PERL_VAL_FLAGS
                && super::shell_cmd::clustered_value_option(text, "IMm", Some("aclnpstuUvwWTX")))
        {
            index += 2;
            continue;
        }
        if text.starts_with('-') {
            index += 1;
            continue;
        }
        return Some(word);
    }
    None
}
