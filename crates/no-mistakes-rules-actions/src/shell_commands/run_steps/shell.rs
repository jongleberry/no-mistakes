//! Shell defaults and platform detection for workflow run steps.

use crate::run_scripts::is_bourne_shell;
use crate::yaml_document::Document;

pub(super) fn key_name(document: &Document, key: usize) -> String {
    document
        .scalar_or_primitive(key)
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn default_shell(document: &Document, owner: usize) -> Option<&str> {
    let run = document.field(document.field(owner, "defaults")?, "run")?;
    document.scalar(document.field(run, "shell")?)
}

pub(super) fn posix_template(shell: &str) -> bool {
    is_bourne_shell(shell)
}

pub(super) fn names_windows(document: &Document, id: usize) -> bool {
    if let Some(label) = document.scalar(id) {
        let label = label.to_ascii_lowercase();
        return label == "windows" || label.starts_with("windows-");
    }
    if let Some(labels) = document.field(id, "labels") {
        return names_windows(document, labels);
    }
    document
        .sequence(id)
        .is_some_and(|items| items.iter().any(|&item| names_windows(document, item)))
}

#[derive(Clone, Copy)]
pub(super) struct ShellBehavior {
    pub(super) errexit: bool,
    pub(super) pipefail: bool,
}

/// The failure behavior GitHub gives a POSIX step shell. Unspecified POSIX
/// steps stop at a failed command but do not enable `pipefail`; the built-in
/// `bash` does both. A custom template proves only the options it spells out.
pub(super) fn shell_behavior(template: Option<&str>) -> ShellBehavior {
    let Some(template) = template.map(str::trim) else {
        return ShellBehavior {
            errexit: true,
            pipefail: false,
        };
    };
    if template == "bash" {
        return ShellBehavior {
            errexit: true,
            pipefail: true,
        };
    }
    if template == "sh" {
        return ShellBehavior {
            errexit: true,
            pipefail: false,
        };
    }
    let words: Vec<_> = template.split_whitespace().collect();
    ShellBehavior {
        errexit: words.iter().any(|word| short_option_has(word, 'e')),
        pipefail: words
            .iter()
            .any(|word| short_option_has(word, 'o') && word.contains("pipefail"))
            || words.windows(2).any(|pair| {
                pair[1] == "pipefail"
                    && pair[0]
                        .strip_prefix('-')
                        .filter(|flags| !flags.starts_with('-'))
                        .is_some_and(|flags| flags.ends_with('o'))
            }),
    }
}

fn short_option_has(word: &str, wanted: char) -> bool {
    let Some(flags) = word
        .strip_prefix('-')
        .filter(|flags| !flags.starts_with('-'))
    else {
        return false;
    };
    for flag in flags.chars() {
        if flag == wanted {
            return true;
        }
        if matches!(flag, 'c' | 'o') {
            return false;
        }
    }
    false
}
