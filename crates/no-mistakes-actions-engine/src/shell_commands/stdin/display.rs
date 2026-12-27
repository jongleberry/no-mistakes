//! Proves whether an `echo` or `printf` command's output is strictly
//! displayed (or discarded to a safe file / `$GITHUB_STEP_SUMMARY`).

use super::super::{Text, Word};
use super::display_filters::{is_display_filter_stage, printf_target_var, var_is_used};
use super::redirect::{stdout_fd_state, FdTarget};
use super::{printed_command, Printer};
use tree_sitter::Node;

pub(super) enum RedirectOutcome {
    StillStdout,
    DivertedSafe,
    Unsafe,
}

pub(in crate::shell_commands) fn printer_is_harmless(
    source: &Text,
    root: Node<'_>,
    node: Node<'_>,
    outer_printed: bool,
    printer: &Printer,
    args: &[Word],
) -> bool {
    if matches!(printer, Printer::Printf) {
        if let Some(var) = printf_target_var(args) {
            return !var_is_used(source, root, node, var);
        }
    }
    stdout_is_just_printed(source, root, node, outer_printed)
}

pub(in crate::shell_commands) fn stdout_is_just_printed(
    source: &Text,
    root: Node<'_>,
    node: Node<'_>,
    outer_printed: bool,
) -> bool {
    if node.kind() == "command" {
        match display_redirect(source, node.named_children(&mut node.walk())) {
            RedirectOutcome::DivertedSafe => return true,
            RedirectOutcome::Unsafe => return false,
            RedirectOutcome::StillStdout => {}
        }
    }
    let mut current = node;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "program"
            | "list"
            | "compound_statement"
            | "subshell"
            | "if_statement"
            | "elif_clause"
            | "else_clause"
            | "for_statement"
            | "c_style_for_statement"
            | "while_statement"
            | "until_statement"
            | "case_statement"
            | "case_item"
            | "do_group"
            | "negated_command" => current = parent,
            "redirected_statement" => {
                match display_redirect(
                    source,
                    parent.children_by_field_name("redirect", &mut parent.walk()),
                ) {
                    RedirectOutcome::DivertedSafe => return true,
                    RedirectOutcome::Unsafe => return false,
                    RedirectOutcome::StillStdout => current = parent,
                }
            }
            "pipeline" => {
                if !pipeline_tail_is_display(source, parent, current) {
                    return false;
                }
                current = parent;
            }
            "command_substitution" => {
                return subst_is_harmless(source, root, parent, outer_printed);
            }
            "process_substitution" => {
                return parent.parent().is_some_and(|cmd| {
                    cmd.kind() == "command"
                        && is_display_filter_stage(source, cmd, Some(parent))
                        && stdout_is_just_printed(source, root, cmd, outer_printed)
                });
            }
            _ => return false,
        }
    }
    outer_printed
}

pub(super) fn display_redirect<'a>(
    source: &Text,
    redirects: impl Iterator<Item = Node<'a>>,
) -> RedirectOutcome {
    let state = stdout_fd_state(source, redirects);
    if state.unsafe_file || state.fd1 == FdTarget::Unknown {
        RedirectOutcome::Unsafe
    } else if state.fd1 == FdTarget::Pipe {
        RedirectOutcome::StillStdout
    } else if state.safe_file
        || matches!(
            state.fd1,
            FdTarget::Stderr | FdTarget::File(_) | FdTarget::Closed
        )
    {
        RedirectOutcome::DivertedSafe
    } else {
        RedirectOutcome::StillStdout
    }
}

fn pipeline_tail_is_display(source: &Text, pipeline: Node<'_>, current: Node<'_>) -> bool {
    let stages: Vec<_> = pipeline.named_children(&mut pipeline.walk()).collect();
    let Some(idx) = stages.iter().position(|s| s.id() == current.id()) else {
        return false;
    };
    stages[idx + 1..]
        .iter()
        .all(|stage| is_display_filter_stage(source, *stage, None))
}

fn subst_is_harmless(source: &Text, root: Node<'_>, subst: Node<'_>, outer_printed: bool) -> bool {
    let mut current = subst;
    while let Some(parent) = current.parent() {
        if matches!(
            parent.kind(),
            "string" | "concatenation" | "translated_string"
        ) {
            current = parent;
            continue;
        }
        if parent.kind() != "command" {
            return false;
        }
        let words = super::words(source, parent);
        let Some((printer, args)) = printed_command(&words) else {
            return false;
        };
        return printer_is_harmless(source, root, parent, outer_printed, &printer, args);
    }
    false
}
