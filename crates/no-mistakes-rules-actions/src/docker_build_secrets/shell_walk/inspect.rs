//! What one command does: change directory, build an image or run a script.

use super::super::shell_args::{docker_build_args, unquote};
use super::super::shell_docker::scan_docker_build_args;
use super::super::shell_invoke::{handle_shell_invocation, parse_cd_target, DirState, Site};
use super::variables::{self, ShellVariables};
use super::{constants, ShellWalker};
use crate::launchers::wrappers::{
    env_split_string, read_wrappers, UnreadWrapper, WrapperOutcome, WrapperWord,
};
use tree_sitter::Node;

impl<'t> ShellWalker<'_, '_, 't> {
    pub(super) fn inspect_command(&mut self, node: Node<'t>, dir: &mut DirState) {
        let mut words = Vec::new();
        let mut nodes = Vec::new();
        for child in node.named_children(&mut node.walk()) {
            if !matches!(child.kind(), "variable_assignment" | "file_redirect") {
                words.push((&self.script[child.byte_range()], child.start_position().row));
                nodes.push(if child.kind() == "command_name" {
                    child.named_child(0).unwrap_or(child)
                } else {
                    child
                });
            }
        }
        if let Some(target) = parse_cd_target(&words) {
            *dir = constants::step_cd(&self.directory, node, dir.clone(), target);
            return;
        }
        if words
            .first()
            .is_some_and(|&(w, _)| self.cd_functions.contains(unquote(w)))
        {
            *dir = DirState::Unknown;
            return;
        }
        let wrapper_words: Vec<_> = words
            .iter()
            .zip(&nodes)
            .map(|(&(text, _), word_node)| WrapperWord {
                text,
                dynamic: !variables::is_literal(*word_node, text),
                may_split: node_may_split(*word_node, text),
            })
            .collect();
        let wrapped = match read_wrappers(&wrapper_words) {
            WrapperOutcome::NoCommand => return,
            WrapperOutcome::Unread(unread) => {
                if unread_may_hide_build_or_script(&words, &wrapper_words, &unread) {
                    let line = self.ctx.base_line + words[unread.token_index].1;
                    let reason = format!(
                        "cannot read `{}` wrapper option `{}`",
                        unread.wrapper, unread.token
                    );
                    self.ctx.report_unresolved(line, &reason, self.diagnostics);
                }
                return;
            }
            WrapperOutcome::Command(wrapped) => wrapped,
        };
        let mut cmd_dir = dir.clone();
        for folder in &wrapped.folders {
            cmd_dir = cmd_dir.step(folder);
        }
        let words = &words[wrapped.command_index..];
        let Some(&(cmd, cmd_row)) = words.first() else {
            return;
        };
        if unquote(cmd).rsplit('/').next().unwrap_or(cmd) == "docker" {
            if let Some((sub, args)) = docker_build_args(&words[1..]) {
                let variables = ShellVariables {
                    script: self.script,
                    assignments: &self.assignments,
                    command: node,
                    env: self.ctx.env,
                    options: self.ctx.options,
                    env_effects: &wrapped.env_effects,
                    command_nodes: &nodes,
                };
                let args_nodes = &nodes[nodes.len() - args.len()..];
                scan_docker_build_args(
                    self.ctx,
                    sub,
                    args,
                    args_nodes,
                    &variables,
                    self.diagnostics,
                );
            }
        } else {
            let (root, script, origin) = (self.root, self.script, self.ctx.script_origin);
            let skipped = nodes.len() - words.len();
            let resolve =
                |index: usize| constants::script_path(root, nodes[skipped + index], script, origin);
            let site = Site {
                row: cmd_row,
                resolve: &resolve,
            };
            handle_shell_invocation(
                self.ctx,
                words,
                cmd_dir,
                site,
                self.depth,
                self.diagnostics,
                self.invoked,
            );
        }
    }
}

fn node_may_split(node: Node<'_>, text: &str) -> bool {
    !variables::is_literal(node, text) && (text.contains("${{") || unquoted_dynamic(node))
}

fn unquoted_dynamic(node: Node<'_>) -> bool {
    match node.kind() {
        "string" | "raw_string" => false,
        "concatenation" => node.named_children(&mut node.walk()).any(unquoted_dynamic),
        _ => true,
    }
}

fn unread_may_hide_build_or_script(
    words: &[(&str, usize)],
    wrapper_words: &[WrapperWord<'_>],
    unread: &UnreadWrapper<'_>,
) -> bool {
    if unread.wrapper == "env" && env_split_string(unread.token).is_some() {
        return true;
    }
    let start = if wrapper_words[unread.token_index].dynamic {
        unread.token_index
    } else {
        unread.token_index + 1
    };
    words[start..]
        .iter()
        .zip(&wrapper_words[start..])
        .any(|(&(raw, _), w)| {
            let text = unquote(raw);
            let base = text.rsplit('/').next().unwrap_or(text);
            w.dynamic
                || text.starts_with("./")
                || text.ends_with(".sh")
                || text == "."
                || matches!(
                    base,
                    "docker"
                        | "bash"
                        | "sh"
                        | "zsh"
                        | "dash"
                        | "ash"
                        | "ksh"
                        | "source"
                        | "env"
                        | "sudo"
                        | "nohup"
                        | "exec"
                        | "time"
                        | "command"
                        | "builtin"
                        | "noglob"
                )
        })
}
