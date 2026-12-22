use super::shell_args::{docker_build_args, skip_wrappers, unquote};
use super::shell_build::ShellScanCtx;
use super::shell_docker::scan_docker_build_args;
use super::shell_invoke::{handle_shell_invocation, parse_cd_target, DirState, InvokedScript};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use tree_sitter::Node;
pub(super) mod constants;
mod lists;

pub(super) struct ShellWalker<'a, 'b> {
    pub(super) ctx: &'a ShellScanCtx<'a>,
    pub(super) script: &'a str,
    pub(super) depth: usize,
    pub(super) diagnostics: &'b mut AnalysisDiagnostics,
    pub(super) invoked: &'b mut Vec<InvokedScript>,
    pub(super) directory: Option<(usize, String)>,
    pub(super) cd_functions: std::collections::BTreeSet<String>,
}

impl ShellWalker<'_, '_> {
    pub(super) fn walk(&mut self, node: Node<'_>, dir: &mut DirState) {
        match node.kind() {
            "subshell" | "command_substitution" | "process_substitution" => {
                let (mut sub_dir, saved_fns) = (dir.clone(), self.cd_functions.clone());
                self.walk_children(node, &mut sub_dir);
                self.cd_functions = saved_fns;
            }
            "function_definition" => {
                let mut fn_dir = dir.clone();
                self.walk_children(node, &mut fn_dir);
                if fn_dir != *dir {
                    if let Some(name) = node.child_by_field_name("name") {
                        let fn_name = unquote(&self.script[name.byte_range()]);
                        self.cd_functions.insert(fn_name.to_owned());
                    }
                }
            }
            "pipeline" => {
                let before = dir.clone();
                let mut last_dir = before.clone();
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor).filter(|c| !c.is_extra()) {
                    let mut stage_dir = before.clone();
                    self.walk(child, &mut stage_dir);
                    last_dir = stage_dir;
                }
                *dir = before.join(last_dir);
            }
            "list" => self.walk_list(node, dir),
            "if_statement" => self.walk_if(node, dir),
            "case_statement" => self.walk_case(node, dir),
            "while_statement" | "for_statement" | "c_style_for_expression" => {
                let before = dir.clone();
                let mut loop_dir = before.clone();
                self.walk_children(node, &mut loop_dir);
                *dir = before.join(loop_dir);
            }
            "command" => {
                self.inspect_command(node, dir);
                self.walk_children(node, dir);
            }
            _ => self.walk_children(node, dir),
        }
    }

    fn walk_children(&mut self, node: Node<'_>, dir: &mut DirState) {
        for child in node.named_children(&mut node.walk()) {
            self.walk(child, dir);
        }
    }

    fn walk_list(&mut self, node: Node<'_>, dir: &mut DirState) {
        let (left, right, op) = {
            let mut cursor = node.walk();
            let mut named = node.named_children(&mut cursor).filter(|c| !c.is_extra());
            let (left, right) = (named.next(), named.next());
            let op = node
                .children(&mut node.walk())
                .find_map(|ch| matches!(ch.kind(), "&&" | "||").then(|| ch.kind()));
            (left, right, op)
        };
        let (Some(left), Some(right)) = (left, right) else {
            self.walk_children(node, dir);
            return;
        };
        let before = dir.clone();
        match op {
            Some("&&") => {
                self.walk_success(left, dir);
                self.walk(right, dir);
                *dir = before.join(dir.clone());
            }
            Some("||") => {
                let mut left_dir = before.clone();
                self.walk(left, &mut left_dir);
                let mut right_dir = before;
                self.walk(right, &mut right_dir);
                *dir = left_dir.join(right_dir);
            }
            _ => {
                self.walk(left, dir);
                self.walk(right, dir);
            }
        }
    }
    fn walk_if(&mut self, node: Node<'_>, dir: &mut DirState) {
        let before = dir.clone();
        let mut then_dir = before.clone();
        let mut branch_dirs = Vec::new();
        let mut has_else = false;
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            match child.kind() {
                "elif_clause" => {
                    let mut elif_dir = before.clone();
                    self.walk_children(child, &mut elif_dir);
                    branch_dirs.push(elif_dir);
                }
                "else_clause" => {
                    has_else = true;
                    let mut else_dir = before.clone();
                    self.walk_children(child, &mut else_dir);
                    branch_dirs.push(else_dir);
                }
                _ => self.walk(child, &mut then_dir),
            }
        }
        if !has_else {
            branch_dirs.push(before);
        }
        *dir = branch_dirs.into_iter().fold(then_dir, DirState::join);
    }

    fn walk_case(&mut self, node: Node<'_>, dir: &mut DirState) {
        let before = dir.clone();
        let (mut joined, mut fallthrough, mut cursor) = (before.clone(), None, node.walk());
        for child in node.named_children(&mut cursor).filter(|c| !c.is_extra()) {
            let entry = (child.kind() == "case_item")
                .then(|| fallthrough.take())
                .flatten()
                .unwrap_or_else(|| before.clone());
            let mut arm_dir = entry;
            self.walk(child, &mut arm_dir);
            if child.kind() == "case_item" {
                joined = joined.join(arm_dir.clone());
                if child
                    .children(&mut child.walk())
                    .any(|c| matches!(c.kind(), ";&" | ";;&"))
                {
                    fallthrough = Some(before.clone().join(arm_dir));
                }
            }
        }
        *dir = joined;
    }

    fn inspect_command(&mut self, node: Node<'_>, dir: &mut DirState) {
        let mut words = Vec::new();
        for child in node.named_children(&mut node.walk()) {
            if !matches!(child.kind(), "variable_assignment" | "file_redirect") {
                words.push((&self.script[child.byte_range()], child.start_position().row));
            }
        }
        if let Some(target) = parse_cd_target(&words) {
            let target = constants::target(&self.directory, node, target);
            *dir = dir.clone().step(target);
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
                scan_docker_build_args(self.ctx, sub, args, self.diagnostics);
            }
        } else {
            handle_shell_invocation(
                self.ctx,
                words,
                cmd_dir,
                cmd_row,
                self.depth,
                self.diagnostics,
                self.invoked,
            );
        }
    }
}

#[cfg(test)]
mod tests;
