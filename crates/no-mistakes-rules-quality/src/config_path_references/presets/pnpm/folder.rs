//! The folder a command starts in, relative to the repository root. The root is
//! `""`, and `None` is a folder that is not known from the workflow.
use no_mistakes_rules_actions::shell_words::{self, Word};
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

/// The folder after the commands in `script`, which starts in `folder`.
/// A `cd` inside a closed subshell `(...)` does not leak out.
pub(super) fn after(script: &str, mut folder: Option<String>) -> Option<String> {
    let commands = shell_words::commands(script).commands;
    let mut subshells = Vec::new();
    for words in &commands {
        let mut opens = 0usize;
        let mut closes = 0usize;
        for word in words {
            let text = word.text.as_str();
            if text.starts_with('(') {
                opens += text.bytes().take_while(|&b| b == b'(').count();
            }
            if text.ends_with(')') && !text.contains('=') {
                closes += text.bytes().rev().take_while(|&b| b == b')').count();
            }
        }
        for _ in 0..opens {
            subshells.push(folder.clone());
        }
        if let Some(target) = change(words) {
            folder = target.and_then(|target| enter(folder.as_deref(), target));
        }
        for _ in 0..closes {
            if let Some(saved) = subshells.pop() {
                folder = saved;
            }
        }
    }
    folder
}

/// Where a `cd` command goes. The inner `None` is a target that is not written.
fn change(words: &[Word]) -> Option<Option<&str>> {
    let mut words = words
        .iter()
        .map(|word| word.text.trim_matches(['(', ')']))
        .filter(|text| !text.is_empty())
        .skip_while(|text| matches!(*text, "{" | "if" | "then" | "else" | "do" | "command"));
    match words.next()? {
        "cd" | "pushd" => Some(words.find(|text| !matches!(*text, "--" | "-P" | "-L"))),
        "popd" => Some(None),
        _ => None,
    }
}
