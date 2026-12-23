//! Shells: a program like any other, whose `-c` script can also be read.

use super::resolve::Run;
use super::under::is_diagnostic;
use super::{scan_at, unwrapped, Context, Hit, MAX_NESTED_DEPTH};
use crate::run_command_policy::judge::scan_nested;
use std::collections::BTreeSet;

/// Where a shell call takes its commands from.
enum Source {
    /// The `-c` script at this word.
    Argument(usize),
    /// A script file, which `except` may excuse.
    File,
    /// `--version` and `--help` run no script.
    Nothing,
    /// Commands this pass cannot find, so `except` cannot excuse the shell.
    Unread(String),
}

const STDIN: &str = "its script comes from standard input, which is not read";

impl Run<'_, '_> {
    pub(super) fn shell(&self, index: usize, name: &str, hits: &mut Vec<Hit>) {
        let before = unwrapped(hits);
        match self.source(index + 1) {
            Source::Unread(reason) if self.under => {
                return self.unread_under(index, reason, hits);
            }
            Source::Unread(reason) => return self.unknown(index, reason, hits),
            Source::Argument(operand) => {
                let script = self.words.value(operand);
                let Some(script) = script.filter(|_| self.script.depth < MAX_NESTED_DEPTH) else {
                    let reason = format!("the script passed to `{name} -c` cannot be read");
                    if self.under {
                        return self.unread_under(index, reason, hits);
                    }
                    return self.unknown(index, reason, hits);
                };
                let line = self.words.words[operand].line - 1;
                let depth = self.script.depth + 1;
                let env = self.shell_env(index);
                // The command pass reads this script when it judges the shell.
                // It does not read `dash -c`, so that script is read here.
                if self.under && !self.reads_script(name, index) {
                    scan_nested(
                        script,
                        self.script.context.compiled,
                        line,
                        depth,
                        &env,
                        hits,
                    );
                }
                // A new shell has none of this script's functions.
                scan_at(
                    script,
                    Context {
                        under: self.under,
                        read: self.script_is_read(name, index),
                        env,
                        ..self.script.context.clone()
                    },
                    BTreeSet::new(),
                    line,
                    depth,
                    hits,
                );
                if self.under {
                    // The command pass judges every shell it is given.
                    self.judge(index, hits);
                    return;
                }
            }
            Source::File | Source::Nothing => {}
        }
        if unwrapped(hits) == before {
            self.external(index, None, hits);
        }
    }

    /// A wrapped shell whose commands this pass cannot find. Say so unless the
    /// command pass already does, or the script is on standard input, which
    /// nothing reads with or without a wrapper.
    fn unread_under(&self, index: usize, reason: String, hits: &mut Vec<Hit>) {
        if reason != STDIN && !self.command_hits(index).iter().any(is_diagnostic) {
            self.unknown(index, reason, hits);
        }
        self.judge(index, hits);
    }

    /// Read the options from word `at` the way Bash does.
    fn source(&self, mut at: usize) -> Source {
        let (mut command, mut stdin) = (false, false);
        while let Some(text) = self.words.text(at) {
            if self.words.dynamic[at] {
                // A path names a file, and so does a last word. Anything else
                // could be `-c`, with the script after it.
                if command || text.contains('/') || at + 1 == self.words.words.len() {
                    break;
                }
                let reason = format!("its argument `{text}` is only known at run time");
                return Source::Unread(reason);
            }
            match text {
                "-" | "--" => {
                    at += 1;
                    break;
                }
                "--norc" | "--noprofile" | "--posix" | "--login" | "--noediting"
                | "--restricted" | "--verbose" => at += 1,
                "--rcfile" | "--init-file" => at += 2,
                "--version" | "--help" => return Source::Nothing,
                _ if text.starts_with("--") => {
                    return Source::Unread(format!("its option `{text}` is not recognized"));
                }
                _ if text.len() > 1 && text.starts_with(['-', '+']) => {
                    command |= text.starts_with('-') && text.contains('c');
                    stdin |= text.starts_with('-') && text.contains('s');
                    // Each `o` or `O` in a cluster takes one of the next words.
                    at += 1 + text.matches(['o', 'O']).count();
                }
                _ => break,
            }
        }
        match (at < self.words.words.len(), command) {
            (true, true) => Source::Argument(at),
            (true, false) if !stdin => Source::File,
            (false, true) => Source::Unread("`-c` has no script".into()),
            _ => Source::Unread(STDIN.into()),
        }
    }
}
