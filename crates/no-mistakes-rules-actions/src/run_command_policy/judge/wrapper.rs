//! `requireWrapper`: every external command in a script must be started by the
//! configured wrapper.
//!
//! The word scanner the command policies use splits on separators, so it cannot
//! tell a `for` header from a command. This pass needs every command and nothing
//! else, so it walks the Bash grammar and lexes the words of each command.
//!
//! It also applies the `commands` entries to what the wrapper starts, where the
//! command pass does not read it, and lexes a whole text to follow `requireEnv`.

use super::operands::descend;
use super::{unanalyzable, EnvState, Hit, HitKind, MAX_NESTED_DEPTH};
use crate::download_integrity::words::Word;
use crate::run_command_policy::options::{CompiledOptions, CompiledWrapper};
use functions::Functions;
use order::{Order, Runs, Shell};
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;
use tree_sitter::Node;

mod builtins;
mod functions;
mod heredoc;
mod order;
mod parse;
mod policies;
mod resolve;
mod runner_var;
mod shells;
mod starts;
#[cfg(test)]
mod tests;
mod under;
mod variable;
mod words;

/// What one text is checked against, and how it is reached.
#[derive(Clone)]
struct Context<'a> {
    compiled: &'a CompiledOptions,
    wrapper: &'a CompiledWrapper,
    /// Findings of the command pass that a finding under the wrapper replaces.
    replaced: &'a RefCell<Vec<Hit>>,
    /// Function bodies and counting state, shared by every text of one script.
    shell: &'a Shell,
    env: EnvState,
    /// The wrapper started the shell that reads this text.
    under: bool,
    /// The command pass's routine reads this text, so it judges its commands.
    read: bool,
}

/// One text to check: the step's own, or one it runs: a literal `bash -c`
/// script, a `trap` action or a here-document substitution.
struct Script<'a> {
    context: Context<'a>,
    text: &'a str,
    /// Where the environment may first change, found once when needed.
    first_change: OnceCell<Option<usize>>,
    functions: Functions,
    order: Order,
    line_offset: usize,
    depth: usize,
    /// The grammar already flags this text, so one diagnostic covers it.
    has_error: bool,
    /// Assigned or unset runner vars in this text.
    assigned_runner_vars: BTreeSet<String>,
}

impl Script<'_> {
    fn unparsed(&self, line: usize, hits: &mut Vec<Hit>) {
        self.context.shell.unparsed.set(true);
        hits.push(unparsed(line));
    }

    /// `except` is the name an entry needs, or `None` when no entry can help.
    fn report(
        &self,
        word: &Word,
        reason: Option<String>,
        except: Option<String>,
        hits: &mut Vec<Hit>,
    ) {
        hits.push(Hit {
            line: word.line,
            kind: HitKind::Unwrapped {
                command: word.text.clone(),
                wrapper: self.context.wrapper.command.clone(),
                reason,
                except,
            },
        });
    }
}

/// Appends the wrapper findings to `hits`, which holds the command findings.
/// With `commands`, each entry also applies under the wrapper.
pub(super) fn scan(
    script: &str,
    compiled: &CompiledOptions,
    wrapper: &CompiledWrapper,
    env: &EnvState,
    hits: &mut Vec<Hit>,
) {
    let replaced = RefCell::new(Vec::new());
    let shell = Shell::default();
    let context = Context {
        compiled,
        wrapper,
        replaced: &replaced,
        shell: &shell,
        env: env.clone(),
        under: false,
        read: true,
    };
    let mut found = Vec::new();
    let runs = scan_at(script, context, BTreeSet::new(), 0, 0, &mut found);
    let over = shell.over(&runs, wrapper);
    found.extend(over);
    hits.append(&mut found);
    for hit in replaced.into_inner() {
        if let Some(at) = hits.iter().position(|item| *item == hit) {
            hits.remove(at);
        }
    }
}

/// `inherited` names the functions this text can already call, which is only
/// non-empty when the same shell runs it. With `maxPerStep`, returns the wrapped
/// commands the text starts, none when it is itself under the wrapper.
fn scan_at(
    text: &str,
    context: Context<'_>,
    inherited: BTreeSet<String>,
    line_offset: usize,
    depth: usize,
    hits: &mut Vec<Hit>,
) -> Runs {
    let Some((text, tree)) = parse::parse(text) else {
        context.shell.unparsed.set(true);
        hits.push(unparsed(line_offset + 1));
        return Runs::none();
    };
    let assigned_runner_vars = if runner_var::uses_runner_var(&context.wrapper.except) {
        runner_var::assigned_in_tree(tree.root_node(), &text)
    } else {
        BTreeSet::new()
    };
    let script = Script {
        context,
        text: &text,
        first_change: OnceCell::new(),
        functions: Functions::collect(tree.root_node(), &text, inherited),
        order: Order::default(),
        line_offset,
        depth,
        has_error: tree.root_node().has_error(),
        assigned_runner_vars,
    };
    let mut pending: Vec<Node<'_>> = vec![tree.root_node()];
    let mut unparsed_line = None;
    while let Some(node) = pending.pop() {
        if node.is_error() || node.is_missing() {
            unparsed_line.get_or_insert(line_offset + node.start_position().row + 1);
        }
        // A command the parser had to repair is a guess, not a finding.
        if node.kind() == "command" && !node.has_error() {
            resolve::command(&script, node, hits);
        }
        if node.kind() == "heredoc_body" {
            heredoc::scan(&script, node, hits);
        } else {
            descend(node, &mut pending);
        }
    }
    let unparsed_line = unparsed_line.or(script.has_error.then_some(line_offset + 1));
    if let Some(line) = unparsed_line {
        script.unparsed(line, hits);
    }
    if script.context.wrapper.max_per_step.is_none() {
        return Runs::none();
    }
    let shell = script.context.shell;
    script.order.read(tree.root_node(), &text, shell)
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
