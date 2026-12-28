//! The `submodule` operand after Git global options.

use super::super::super::Word;

pub(super) fn submodule_index_after_git(args: &[Word]) -> Option<usize> {
    let mut at = 0;
    while let Some(word) = args.get(at) {
        match word.text() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => at += 2,
            "--no-pager"
            | "--paginate"
            | "-p"
            | "-P"
            | "--bare"
            | "--no-replace-objects"
            | "--literal-pathspecs"
            | "--glob-pathspecs"
            | "--noglob-pathspecs"
            | "--icase-pathspecs"
            | "--no-optional-locks"
            | "--no-lazy-fetch"
            | "--no-advice" => at += 1,
            text if git_takes_equals(text) => at += 1,
            _ => break,
        }
    }
    (args.get(at).is_some_and(|word| word.text() == "submodule")).then_some(at)
}

fn git_takes_equals(text: &str) -> bool {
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
