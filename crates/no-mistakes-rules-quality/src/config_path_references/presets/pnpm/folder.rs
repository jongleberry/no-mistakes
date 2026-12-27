//! The folder a command starts in, relative to the repository root. The root is
//! `""`, and `None` is a folder that is not known from the workflow.
use no_mistakes_actions_engine::shell_words::{self, Word};
use serde_yaml::Value;

const WORKSPACE: [&str; 3] = [
    "${{github.workspace}}",
    "$GITHUB_WORKSPACE",
    "${GITHUB_WORKSPACE}",
];

/// The `working-directory` of a step, or of the `defaults` around it.
pub(super) fn setting(value: &Value) -> Option<&str> {
    value.get("working-directory")?.as_str()
}

/// The folder after `cd folder` in `base`.
pub(super) fn enter(base: Option<&str>, folder: &str) -> Option<String> {
    let folder = folder.trim();
    let workspace = WORKSPACE.iter().find_map(|root| folder.strip_prefix(root));
    let (base, folder) = match workspace {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            ("", rest.trim_start_matches('/'))
        }
        _ => (base?, folder),
    };
    if folder.starts_with(['/', '~', '-']) || folder.contains(['$', '`']) {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in folder.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The folder a command at `pnpm_start` in `source` starts in, given initial
/// `folder`. Closed subshells, command substitutions, and heredoc bodies are
/// blanked via `tree-sitter-bash` (leaving `$` for substitutions) and quoted
/// scripts such as `bash -c "cd apps && ..."` are descended into.
pub(super) fn at(source: &str, pnpm_start: usize, mut folder: Option<String>) -> Option<String> {
    for visible in shell_words::bash_bounds::visible_prefixes(source, pnpm_start) {
        for words in shell_words::commands(&visible).commands {
            if let Some(target) = change(&words) {
                folder = target.and_then(|target| enter(folder.as_deref(), target));
            }
        }
    }
    folder
}

/// Where a `cd` command goes. The inner `None` is a target that is not written.
fn change(words: &[Word]) -> Option<Option<&str>> {
    let (first, rest) = after_open_substitution(words);
    let mut words = first
        .into_iter()
        .chain(rest.iter().map(|word| word.text.as_str()))
        .map(|text| text.trim_matches(['(', ')']))
        .filter(|text| !text.is_empty())
        .skip_while(|text| {
            matches!(
                *text,
                "!" | "{"
                    | "if"
                    | "elif"
                    | "then"
                    | "else"
                    | "do"
                    | "while"
                    | "until"
                    | "time"
                    | "command"
            )
        });
    match words.next()? {
        "cd" | "pushd" => Some(words.find(|text| !matches!(*text, "--" | "-P" | "-L"))),
        "popd" => Some(None),
        _ => None,
    }
}

/// Start after the last open `$(` or backtick; closed substitutions are already blanked.
fn after_open_substitution(words: &[Word]) -> (Option<&str>, &[Word]) {
    for (index, word) in words.iter().enumerate().rev() {
        let after_dollar = word.text.rfind("$(").map(|pos| pos + 2);
        let after_tick = word.text.rfind('`').map(|pos| pos + 1);
        if let Some(offset) = after_dollar.into_iter().chain(after_tick).max() {
            return (Some(&word.text[offset..]), &words[index + 1..]);
        }
    }
    (None, words)
}
