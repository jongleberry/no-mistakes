//! Filter-stage and `printf -v` variable-use checks for display-only proof.

use super::super::consumer::is_safe_xargs_flag;
use super::super::{Text, Word};
use super::display::{display_redirect, RedirectOutcome};
use super::{command_head, printed_command};
use crate::launchers::{launcher, Step};
use tree_sitter::Node;

const DISPLAY_FILTERS: &[&str] = &[
    "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "cut", "tr", "sort", "uniq", "wc", "nl",
    "fold", "fmt", "column", "tac", "rev", "tee", "jq", "less", "more",
];

pub(super) fn is_display_filter_stage(
    source: &Text,
    node: Node<'_>,
    allowed_proc_sub: Option<Node<'_>>,
) -> bool {
    let command = if node.kind() == "redirected_statement" {
        if matches!(
            display_redirect(
                source,
                node.children_by_field_name("redirect", &mut node.walk())
            ),
            RedirectOutcome::Unsafe
        ) {
            return false;
        }
        let Some(body) = node.child_by_field_name("body") else {
            return false;
        };
        body
    } else {
        node
    };
    if command.kind() != "command"
        || matches!(
            display_redirect(source, command.named_children(&mut command.walk())),
            RedirectOutcome::Unsafe
        )
        || has_other_process_substitution(command, allowed_proc_sub)
    {
        return false;
    }
    let words = super::words(source, command);
    let Some((head, args)) = command_head(&words) else {
        return false;
    };
    let name = head.base_name();
    if name == "tee" {
        return !args.iter().any(|arg| {
            touches_workflow_file(arg.text())
                || (!arg.text().starts_with('-')
                    && super::redirect::reused_destination(source, command, arg))
        });
    }
    if DISPLAY_FILTERS.contains(&name) {
        return true;
    }
    name == "xargs" && is_display_xargs(args)
}

fn is_display_xargs(args: &[Word]) -> bool {
    let Some(spec) = launcher("xargs") else {
        return false;
    };
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let text = word.text();
        if text == "--" {
            at += 1;
            break;
        }
        match spec.step(text) {
            Step::Command => break,
            Step::Option(width) if word.literal && is_safe_xargs_flag(text) => at += width,
            _ => return false,
        }
    }
    let target = &args[at.min(args.len())..];
    target.is_empty() || printed_command(target).is_some()
}

fn has_other_process_substitution(node: Node<'_>, allowed: Option<Node<'_>>) -> bool {
    let allowed_id = allowed.map(|n| n.id());
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if current.kind() == "process_substitution" && Some(current.id()) != allowed_id {
            return true;
        }
        pending.extend(current.named_children(&mut current.walk()));
    }
    false
}

fn touches_workflow_file(text: &str) -> bool {
    text.contains("GITHUB_ENV") || text.contains("GITHUB_OUTPUT") || text.contains("GITHUB_PATH")
}

pub(super) fn printf_target_var(args: &[Word]) -> Option<&str> {
    let first = args.first()?.text();
    if first == "-v" {
        return args.get(1).map(Word::text);
    }
    first.strip_prefix("-v").filter(|name| !name.is_empty())
}

pub(super) fn var_is_used(source: &Text, root: Node<'_>, skip_node: Node<'_>, var: &str) -> bool {
    let mut pending = vec![root];
    while let Some(current) = pending.pop() {
        if current.id() == skip_node.id() {
            continue;
        }
        if current.kind() == "variable_name" && &source.text[current.byte_range()] == var {
            let assigned = current.parent().is_some_and(|p| {
                p.kind() == "variable_assignment"
                    && p.child_by_field_name("name")
                        .is_some_and(|n| n.id() == current.id())
            });
            if !assigned {
                return true;
            }
        }
        if current.kind() == "command" {
            let words = super::words(source, current);
            if command_head(&words).is_some_and(|(head, _)| head.base_name() == "eval") {
                return true;
            }
        }
        pending.extend(current.named_children(&mut current.walk()));
    }
    false
}
