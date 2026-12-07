use crate::download_integrity::words::{self, Word};
mod options;
use options::{
    directory_flag, noop_directory_flag, NODE_INLINE_FLAGS, NODE_VAL_FLAGS, PERL_VAL_FLAGS,
    PYTHON_VAL_FLAGS, RUBY_VAL_FLAGS, SHELL_INLINE_FLAGS, SHELL_VAL_FLAGS, SUBCMD_VAL_FLAGS,
    TSX_INLINE_FLAGS, TSX_VAL_FLAGS, TS_NODE_VAL_FLAGS,
};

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
        "ts-node" => unwrap_ts_node(words, start),
        "tsx" => {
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
        if let Some(skip) = noop_directory_flag(words, idx, true) {
            idx += skip;
            continue;
        }
        if directory_flag(text, true) {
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

const TS_NODE_BOOL_FLAGS: &str = "pHTshiv";

fn unwrap_ts_node<'a>(words: &'a [Word], mut index: usize) -> Option<ScriptArg<'a>> {
    let mut dir_flag = None;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "--" {
            return words
                .get(index + 1)
                .map(|next| dir_flag.map_or(ScriptArg::Path(next), ScriptArg::DirectoryFlag));
        }
        if TSX_INLINE_FLAGS.contains(&text)
            || text.starts_with("--eval=")
            || super::shell_cmd::clustered_value_option(text, "e", Some(TS_NODE_BOOL_FLAGS))
        {
            return None;
        }
        if let Some(skip) = noop_directory_flag(words, index, false) {
            dir_flag = None;
            index += skip;
            continue;
        }
        if directory_flag(text, false) {
            let separate = !text.contains('=');
            if word.expansion_may_split
                || (separate
                    && words
                        .get(index + 1)
                        .is_some_and(|arg| arg.expansion_may_split))
            {
                return Some(ScriptArg::DirectoryFlag(word));
            }
            dir_flag = Some(word);
            index += 1 + usize::from(separate);
            continue;
        }
        if TS_NODE_VAL_FLAGS.contains(&text)
            || super::shell_cmd::clustered_value_option(text, "PrCOID", Some(TS_NODE_BOOL_FLAGS))
        {
            index += 2;
            continue;
        }
        if text.starts_with('-') {
            index += 1;
            continue;
        }
        return Some(dir_flag.map_or(ScriptArg::Path(word), ScriptArg::DirectoryFlag));
    }
    None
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
            || (value_flags == SHELL_VAL_FLAGS && super::shell_cmd::takes_option_name(text))
            || (value_flags == PYTHON_VAL_FLAGS
                && super::shell_cmd::clustered_value_option(text, "WX", Some("bBdEiIOPqRsSuvx")))
            || (value_flags == RUBY_VAL_FLAGS
                && super::shell_cmd::ruby_clustered_value_option(text))
            || (value_flags == PERL_VAL_FLAGS
                && super::shell_cmd::clustered_value_option(text, "IMm", Some("acflnpstuUvwWTX")))
        {
            index += 2;
            continue;
        }
        if text.starts_with('-') || (value_flags == SHELL_VAL_FLAGS && text.starts_with('+')) {
            index += 1;
            continue;
        }
        return Some(word);
    }
    None
}

#[cfg(test)]
mod tests;
