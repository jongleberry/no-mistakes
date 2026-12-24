//! The command the wrapper starts, where the `commands` entries apply too.

use super::order::{Counts, Runs};
use super::resolve::Run;
use super::{unanalyzable, Hit, HitKind};
use crate::download_integrity::words::{self, basename, Word};
use crate::launchers::{launcher, timeout, Launcher, Step};

/// Findings of the `commands` entries: not diagnostics, not wrapper findings.
pub(super) fn findings(hits: &[Hit]) -> usize {
    hits.iter()
        .filter(|hit| {
            !matches!(
                hit.kind,
                HitKind::Unwrapped { .. } | HitKind::Unanalyzable { .. }
            )
        })
        .count()
}

/// A word with an expansion keeps its quotes in its source text.
pub(super) fn unquoted(word: &str, dynamic: bool) -> &str {
    if dynamic {
        word.trim_start_matches(['"', '\''])
    } else {
        word
    }
}

/// A note that something could not be checked.
pub(super) fn is_diagnostic(hit: &Hit) -> bool {
    matches!(hit.kind, HitKind::Unanalyzable { .. })
}

pub(super) fn is_shell(name: &str) -> bool {
    matches!(name, "bash" | "sh" | "zsh" | "dash" | "ksh")
}

/// Whether the command pass reads past `name` to the command it starts, so no
/// entry ever judges `name` itself.
fn looked_through(name: &str) -> bool {
    let word = |text: &str| Word {
        text: text.to_string(),
        line: 1,
        expansion_may_split: false,
        quoted_expansion: None,
        bare_expansion: None,
        parameter_expansions: Vec::new(),
        header: false,
        quotes: Default::default(),
    };
    words::command_at(&[word(name), word("command-under-test")]).is_none_or(|(_, at)| at > 0)
}

impl Run<'_, '_> {
    /// Word `index` is the wrapper: apply the entries to what it starts.
    pub(super) fn wrapper(&self, index: usize, hits: &mut Vec<Hit>) {
        self.wrapped.set(true);
        if !self.under {
            self.starts(Runs::Wrapped(Counts::ONE, self.words.words[index].line));
        }
        if self.script.context.compiled.commands.is_empty() {
            return;
        }
        let before = findings(hits);
        let inner = Run {
            under: true,
            ..*self
        };
        let name = basename(&self.words.words[index].text);
        if let Some(grammar) = timeout(&name) {
            inner.after_duration(index, &grammar, hits);
        } else if let Some(launcher) = launcher(&name) {
            inner.launched(index, &name, &launcher, false, hits);
        } else if is_shell(&name) {
            inner.shell(index, &name, hits);
        } else {
            inner.opaque(
                index,
                index,
                "its arguments are not ones this rule reads",
                hits,
            );
        }
        // A wrapper the wrapper started is judged like any other command.
        if self.under {
            self.own(index, before, hits);
        }
    }

    /// The command at `index` is judged only when nothing it starts has a
    /// finding, so one command gives one finding.
    pub(super) fn own(&self, index: usize, before: usize, hits: &mut Vec<Hit>) {
        // The command pass reads past a bare word only, not one written by path.
        let word = &self.words.lexed[self.words.prefix + index].text;
        if findings(hits) == before && !looked_through(word) {
            self.judge(index, hits);
        }
    }

    /// Read `timeout [options] duration command`.
    fn after_duration(&self, index: usize, grammar: &Launcher, hits: &mut Vec<Hit>) {
        let mut next = index + 1;
        while let Some(word) = self.words.text(next) {
            match grammar.step(unquoted(word, self.words.dynamic[next])) {
                Step::Option(width) => {
                    let split = (next..next + width).any(|at| self.may_split(at));
                    if split {
                        return self.opaque(
                            index,
                            next,
                            "an option may expand to several words",
                            hits,
                        );
                    }
                    next += width;
                }
                Step::Command if self.may_split(next) => {
                    return self.opaque(
                        index,
                        next,
                        "its duration may expand to other words",
                        hits,
                    );
                }
                Step::Command => return self.at(next + 1, false, false, hits),
                Step::Unknown => {
                    return self.opaque(index, next, "one of its options is not recognized", hits);
                }
            }
        }
    }

    /// Whether word `index` may become no word or several.
    fn may_split(&self, index: usize) -> bool {
        self.words.text(index).is_some_and(|text| {
            self.words.lexed[self.words.prefix + index].expansion_may_split
                || (self.words.dynamic[index] && !text.contains('"'))
        })
    }

    /// What `index` starts cannot be found. Report that only when a word after
    /// `from` could be, or could start, a command an entry names.
    pub(super) fn opaque(&self, index: usize, from: usize, why: &str, hits: &mut Vec<Hit>) {
        let hides = (from + 1..self.words.words.len()).any(|at| {
            let name = basename(&self.words.words[at].text);
            self.words.dynamic[at]
                || self.names_an_entry(&name)
                || launcher(&name).is_some()
                || is_shell(&name)
        });
        if hides {
            let reason = format!("which command it starts is not known, because {why}");
            self.unknown(index, reason, hits);
        }
    }

    pub(super) fn names_an_entry(&self, name: &str) -> bool {
        let commands = &self.script.context.compiled.commands;
        commands.iter().any(|policy| policy.command[0] == name)
    }

    /// The command at `index`, or what it starts, cannot be read.
    pub(super) fn unknown(&self, index: usize, reason: String, hits: &mut Vec<Hit>) {
        let word = &self.words.words[index];
        if !self.under {
            return self.script.report(word, Some(reason), None, hits);
        }
        if self.script.context.compiled.commands.is_empty() {
            return;
        }
        let wrapper = &self.script.context.wrapper.command;
        let under = if basename(&word.text) == *wrapper {
            String::new()
        } else {
            format!(" under `{wrapper}`")
        };
        let detail = format!(
            "runs `{}`{under}, where configured command policies could not be checked: {reason}. Write the command and its script as literal words.",
            word.text
        );
        hits.push(unanalyzable(word.line, word.text.clone(), detail));
    }
}

#[cfg(test)]
mod tests;
