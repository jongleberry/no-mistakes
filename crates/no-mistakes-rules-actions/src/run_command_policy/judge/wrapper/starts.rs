//! Commands that run the command named after their own options.

use super::launchers::{Launcher, Step};
use super::resolve::Run;
use super::{unwrapped, Hit};
use crate::download_integrity::words::is_assignment;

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
        while let Some(word) = self.words.text(next) {
            // A word with an expansion keeps its quotes in its source text.
            let text = if self.words.dynamic[next] {
                word.trim_start_matches(['"', '\''])
            } else {
                word
            };
            // Bash's `time` keyword takes assignments before its command.
            if (launcher.assignments || keyword) && is_assignment(text) {
                next += 1;
                continue;
            }
            match launcher.step(text) {
                // `command -v name`, also as `-pv`, only looks the name up.
                Step::Option(_) if name == "command" && text.contains(['v', 'V']) => return,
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
        let before = unwrapped(hits);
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
        } else if own_work && unwrapped(hits) == before {
            let reason = "it runs outside the wrapper even when the command it starts does not";
            self.external(index, Some(reason), hits);
        }
    }
}
