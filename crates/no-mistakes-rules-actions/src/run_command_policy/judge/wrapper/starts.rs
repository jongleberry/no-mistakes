//! Commands that run another command: launchers and shells.

use super::launchers::{Launcher, Step};
use super::resolve::Run;
use super::{scan_at, Hit, MAX_NESTED_DEPTH};
use crate::download_integrity::words::is_assignment;
use std::collections::BTreeSet;

impl Run<'_, '_> {
    pub(super) fn launched(
        &self,
        index: usize,
        name: &str,
        launcher: &Launcher,
        in_shell: bool,
        hits: &mut Vec<Hit>,
    ) {
        let keyword = in_shell && self.words.text(index) == Some("time");
        let mut next = index + 1;
        while let Some(text) = self.words.text(next) {
            if launcher.assignments && is_assignment(text) {
                next += 1;
                continue;
            }
            match launcher.step(text) {
                // `command -v name` only looks the name up.
                Step::Option(_) if name == "command" && matches!(text, "-v" | "-V") => return,
                Step::Option(width) => next += width,
                Step::Command => break,
                Step::Unknown => {
                    let reason = format!(
                        "cannot tell which command `{name}` starts after its option `{text}`"
                    );
                    self.script
                        .report(&self.words.words[index], Some(reason), hits);
                    return;
                }
            }
        }
        let starts = next < self.words.words.len();
        let before = hits.len();
        if starts {
            let shell = keyword || matches!(name, "command" | "builtin");
            self.at(next, shell, keyword, hits);
        }
        // `xargs` reads its input and starts the command over and over, so
        // bounding each run does not bound `xargs`.
        let own_work = name == "xargs";
        let bare = !starts && !keyword && !matches!(name, "command" | "builtin" | "exec");
        if bare {
            self.external(index, None, hits);
        } else if own_work && hits.len() == before {
            let reason = "it runs outside the wrapper even when the command it starts does not";
            self.external(index, Some(reason), hits);
        }
    }

    /// A shell is a program like any other, and a literal `-c` script can also
    /// be read.
    pub(super) fn shell(&self, index: usize, name: &str, hits: &mut Vec<Hit>) {
        let before = hits.len();
        let operand = self.script_operand(index + 1);
        if let Some(operand) = operand {
            let word = &self.words.words[operand];
            if self.words.dynamic[operand] || self.script.depth >= MAX_NESTED_DEPTH {
                let reason = format!("the script passed to `{name} -c` cannot be read");
                self.script
                    .report(&self.words.words[index], Some(reason), hits);
                return;
            }
            // A new shell has none of this script's functions.
            scan_at(
                &word.text,
                self.script.wrapper,
                BTreeSet::new(),
                word.line - 1,
                self.script.depth + 1,
                hits,
            );
        }
        if hits.len() == before {
            self.external(index, None, hits);
        }
    }

    fn script_operand(&self, mut index: usize) -> Option<usize> {
        while let Some(text) = self.words.text(index) {
            let cluster = text
                .strip_prefix('-')
                .filter(|rest| !rest.starts_with('-'))?;
            if cluster.contains('c') {
                return (index + 1 < self.words.words.len()).then_some(index + 1);
            }
            index += 1 + usize::from(matches!(cluster, "o" | "O"));
        }
        None
    }
}
