//! `requireWrapper`: every external command in a script must be started by the
//! configured wrapper.
//!
//! The word scanner the command policies use splits on separators, so it cannot
//! tell a `case` pattern, a `for` header or a function definition from a
//! command. This pass needs every command and nothing else, so it walks the
//! Bash grammar and lexes only the words of each command.

use super::operands::descend;
use super::{unanalyzable, Hit, HitKind, MAX_NESTED_DEPTH};
use crate::download_integrity::words::Word;
use crate::run_command_policy::options::CompiledWrapper;
use functions::Functions;
use std::collections::BTreeSet;
use tree_sitter::Node;

mod builtins;
mod functions;
mod heredoc;
mod launchers;
mod parse;
mod resolve;
mod shells;
mod starts;
#[cfg(test)]
mod tests;
mod words;

/// One text to check: the step's own, or one it runs: a literal `bash -c`
/// script, a `trap` action or a here-document substitution.
struct Script<'a> {
    wrapper: &'a CompiledWrapper,
    functions: Functions,
    line_offset: usize,
    depth: usize,
    /// The grammar already flags this text, so one diagnostic covers it.
    has_error: bool,
}

impl Script<'_> {
    fn report(&self, word: &Word, reason: Option<String>, hits: &mut Vec<Hit>) {
        hits.push(Hit {
            line: word.line,
            kind: HitKind::Unwrapped {
                command: word.text.clone(),
                wrapper: self.wrapper.command.clone(),
                reason,
            },
        });
    }
}

pub(super) fn scan(script: &str, wrapper: &CompiledWrapper, hits: &mut Vec<Hit>) {
    scan_at(script, wrapper, BTreeSet::new(), 0, 0, hits);
}

/// `inherited` names the functions this text can already call, which is only
/// non-empty when the same shell runs it.
fn scan_at(
    text: &str,
    wrapper: &CompiledWrapper,
    inherited: BTreeSet<String>,
    line_offset: usize,
    depth: usize,
    hits: &mut Vec<Hit>,
) {
    let Some((text, tree)) = parse::parse(text) else {
        hits.push(unparsed(line_offset + 1));
        return;
    };
    let script = Script {
        wrapper,
        functions: Functions::collect(tree.root_node(), &text, inherited),
        line_offset,
        depth,
        has_error: tree.root_node().has_error(),
    };
    let mut pending: Vec<Node<'_>> = vec![tree.root_node()];
    let mut unparsed_line = None;
    while let Some(node) = pending.pop() {
        if node.is_error() || node.is_missing() {
            unparsed_line.get_or_insert(line_offset + node.start_position().row + 1);
        }
        // A command the parser had to repair is a guess, not a finding.
        if node.kind() == "command" && !node.has_error() {
            resolve::command(&script, node, &text, hits);
        }
        if node.kind() == "heredoc_body" {
            heredoc::scan(&script, node, &text, hits);
        } else {
            descend(node, &mut pending);
        }
    }
    if let Some(line) = unparsed_line {
        hits.push(unparsed(line));
    } else if script.has_error {
        hits.push(unparsed(line_offset + 1));
    }
}

/// Findings only: a diagnostic does not show that anything was reported.
fn unwrapped(hits: &[Hit]) -> usize {
    hits.iter()
        .filter(|hit| matches!(hit.kind, HitKind::Unwrapped { .. }))
        .count()
}

fn unparsed(line: usize) -> Hit {
    unanalyzable(
        line,
        String::new(),
        "could not be fully parsed as Bash, so some commands may not have been checked against `requireWrapper`. Fix or simplify the shell syntax in this step.".into(),
    )
}
