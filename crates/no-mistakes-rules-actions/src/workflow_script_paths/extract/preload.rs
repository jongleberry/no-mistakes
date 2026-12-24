//! Modules that `node`, `tsx` and `ts-node` load besides the script.

use super::ScriptArg;
use crate::download_integrity::words::{self, Word};
use no_mistakes_ts_facts::runtime_flags::{
    NODE_INLINE_FLAGS, NODE_VAL_FLAGS, TSX_INLINE_FLAGS, TSX_VAL_FLAGS, TS_NODE_VAL_FLAGS,
};

const MODULE_FLAGS: &[&str] = &[
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "--preload",
    "--test-reporter",
];
const SCRIPT_EXTENSIONS: &[&str] = &[".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"];

/// The repository files that module flags name, each as a word of its own.
/// `arg` is the script the command was found to run.
pub(crate) fn preloads(
    name: &str,
    words: &[Word],
    start: usize,
    arg: Option<&ScriptArg<'_>>,
    all_scripts: bool,
) -> Vec<Word> {
    let script = match arg {
        Some(ScriptArg::DirectoryFlag(_)) => return Vec::new(),
        Some(ScriptArg::Path(word) | ScriptArg::BunPath(word, ..)) => Some(*word),
        Some(ScriptArg::Unsupported(_)) | None => None,
    };
    let Some((runtime, mut index)) = runtime_start(name, words, start, script.is_some()) else {
        return Vec::new();
    };
    let (value_flags, inline_flags) = match runtime.as_str() {
        "node" => (NODE_VAL_FLAGS, NODE_INLINE_FLAGS),
        "tsx" => (TSX_VAL_FLAGS, TSX_INLINE_FLAGS),
        _ => (TS_NODE_VAL_FLAGS, TSX_INLINE_FLAGS),
    };
    let mut loaded = Vec::new();
    while let Some(word) = words.get(index) {
        index += 1;
        let text = word.text.as_str();
        if text == "--"
            || inline_flags.contains(&text)
            || script.is_some_and(|script| std::ptr::eq(script, word))
        {
            break;
        }
        match text.split_once('=') {
            Some((flag, value)) if MODULE_FLAGS.contains(&flag) => {
                let mut value_word = word.clone();
                value_word.text = value.to_string();
                loaded.push(value_word);
            }
            None if value_flags.contains(&text) => {
                if MODULE_FLAGS.contains(&text) {
                    loaded.extend(words.get(index).cloned());
                }
                index += 1;
            }
            _ => {}
        }
    }
    loaded.retain(|word| names_a_file(&word.text, all_scripts));
    loaded
}

/// The runtime a command starts and where its arguments begin. A package runner
/// counts only when it was found to run a script, so printed text does not.
fn runtime_start(
    name: &str,
    words: &[Word],
    start: usize,
    has_script: bool,
) -> Option<(String, usize)> {
    let is_runtime = |name: &str| matches!(name, "node" | "tsx" | "ts-node");
    if is_runtime(name) {
        return Some((name.to_string(), start));
    }
    if !has_script || !matches!(name, "npx" | "pnpx" | "pnpm" | "npm" | "yarn" | "uv") {
        return None;
    }
    words.iter().enumerate().skip(start).find_map(|(at, word)| {
        let found = words::basename(&word.text);
        is_runtime(&found).then(|| (found.to_string(), at + 1))
    })
}

/// A bare specifier such as `tsx` or `dotenv/config` is a package, not a file.
fn names_a_file(value: &str, all_scripts: bool) -> bool {
    value.starts_with('.')
        || value.starts_with('/')
        || value.contains('$')
        || SCRIPT_EXTENSIONS
            .iter()
            .any(|extension| value.ends_with(extension))
        || (!all_scripts && value.contains('/'))
}
