//! What one command does: change directory, build an image or run a script.

use super::super::shell_args::{docker_build_args, skip_wrappers, unquote};
use super::super::shell_docker::scan_docker_build_args;
use super::super::shell_invoke::{handle_shell_invocation, parse_cd_target, DirState, Site};
use super::variables::ShellVariables;
use super::{constants, ShellWalker};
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
        let (words, cmd_dir) = skip_wrappers(&words, dir.clone());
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
