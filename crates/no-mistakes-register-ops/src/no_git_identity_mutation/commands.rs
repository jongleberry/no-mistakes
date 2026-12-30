//! Identity writes among the commands of a parsed shell script.

use no_mistakes_actions_engine::shell_commands::{Script, Word};

/// The offset of each `git` word that starts an identity write, and which
/// commands already account for one.
pub(super) fn identity_writes(script: &Script) -> (Vec<usize>, Vec<bool>) {
    let mut reported = vec![false; script.commands.len()];
    let mut offsets = Vec::new();
    for (index, command) in script.commands.iter().enumerate() {
        // `ssh host git config ...` is seen on the outer command already.
        if command.parent.is_some_and(|parent| reported[parent]) {
            reported[index] = true;
            continue;
        }
        if command.prints_arguments() {
            continue;
        }
        let words = &command.words;
        // Any position, so that `sudo`, `retry` or `xargs` may come first.
        let write = words
            .iter()
            .enumerate()
            .find(|(at, word)| word.base_name() == "git" && writes_identity(&words[at + 1..]));
        if let Some((_, word)) = write {
            reported[index] = true;
            offsets.push(word.offset);
        }
    }
    (offsets, reported)
}

const GIT_VALUE_FLAGS: &[&str] = &[
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
];
const GIT_BOOL_FLAGS: &[&str] = &[
    "--no-pager",
    "--paginate",
    "-p",
    "-P",
    "--bare",
    "--no-replace-objects",
    "--literal-pathspecs",
    "--glob-pathspecs",
    "--noglob-pathspecs",
    "--icase-pathspecs",
    "--no-optional-locks",
    "--no-lazy-fetch",
    "--no-advice",
];

/// Whether the arguments of `git` are `[global options] config ... key value`.
fn writes_identity(args: &[Word]) -> bool {
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let text = word.text();
        if GIT_VALUE_FLAGS.contains(&text) {
            at += 2;
        } else if GIT_BOOL_FLAGS.contains(&text) || takes_equals(text) {
            at += 1;
        } else {
            break;
        }
    }
    let Some(config) = args.get(at) else {
        return false;
    };
    if !config.literal || config.text() != "config" {
        return false;
    }
    let rest = &args[at + 1..];
    let reads = rest.iter().any(|word| {
        matches!(
            word.text(),
            "--get" | "--get-all" | "--get-regexp" | "--get-urlmatch"
        )
    });
    !reads
        && rest.iter().enumerate().any(|(index, word)| {
            matches!(word.text(), "user.name" | "user.email") && index + 1 < rest.len()
        })
}

fn takes_equals(text: &str) -> bool {
    text.split_once('=').is_some_and(|(name, _)| {
        matches!(
            name,
            "--git-dir"
                | "--work-tree"
                | "--namespace"
                | "--config-env"
                | "--exec-path"
                | "--attr-source"
        )
    })
}
