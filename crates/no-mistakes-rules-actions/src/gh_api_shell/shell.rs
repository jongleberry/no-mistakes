//! `tree-sitter-bash` AST walker for `gh api` commands and invoked shell scripts.

use super::shell_dir::first_error_row;
pub(super) use super::shell_dir::{step_dir, DirState, InvokedScript};
use super::{argv, find_gh_api_line, unanalyzable_finding, words, ShellMessageConfig};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use tree_sitter::{Node, Parser};

const MAX_NESTED_DEPTH: usize = 4;

pub(super) struct ScanEnv<'a> {
    pub(super) rel: &'a str,
    pub(super) base_line: usize,
    pub(super) place: Option<&'a str>,
    pub(super) policy: Unanalyzable,
    pub(super) messages: ShellMessageConfig<'a>,
}

pub(super) fn check_script(
    env: &ScanEnv<'_>,
    script: &str,
    initial_dir: DirState,
    depth: usize,
    diagnostics: &mut AnalysisDiagnostics,
    invoked: &mut Vec<InvokedScript>,
) {
    let Some(masked) = mask_github_expressions(script) else {
        if find_gh_api_line(script).is_some() {
            let f = unanalyzable_finding(
                env.rel,
                env.base_line,
                "unclosed `${{` expression in shell script",
            );
            diagnostics.unanalyzable(env.policy, f);
        }
        return;
    };
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let Some(tree) = parser.parse(&masked, None) else {
        if find_gh_api_line(script).is_some() {
            diagnostics.unanalyzable(
                env.policy,
                unanalyzable_finding(env.rel, env.base_line, "failed to parse shell script"),
            );
        }
        return;
    };
    let root = tree.root_node();
    if root.has_error() {
        if find_gh_api_line(script).is_some() {
            let line = env.base_line + first_error_row(root).unwrap_or(0);
            diagnostics.unanalyzable(
                env.policy,
                unanalyzable_finding(env.rel, line, "shell script contains a syntax error"),
            );
        }
        return;
    }
    let mut dir = initial_dir;
    Walker {
        env,
        script,
        depth,
        diagnostics,
        invoked,
    }
    .walk(root, &mut dir);
}

struct Walker<'a, 'b> {
    env: &'a ScanEnv<'a>,
    script: &'a str,
    depth: usize,
    diagnostics: &'b mut AnalysisDiagnostics,
    invoked: &'b mut Vec<InvokedScript>,
}

impl Walker<'_, '_> {
    fn walk(&mut self, node: Node<'_>, dir: &mut DirState) {
        match node.kind() {
            "subshell"
            | "command_substitution"
            | "process_substitution"
            | "function_definition" => {
                let mut sub = dir.clone();
                self.walk_children(node, &mut sub);
            }
            "pipeline" => {
                let before = dir.clone();
                let mut last = before.clone();
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor).filter(|c| !c.is_extra()) {
                    let mut stage = before.clone();
                    self.walk(child, &mut stage);
                    last = stage;
                }
                *dir = before.join(last);
            }
            "if_statement" | "case_statement" | "while_statement" | "for_statement" => {
                let before = dir.clone();
                let mut branch = before.clone();
                self.walk_children(node, &mut branch);
                *dir = before.join(branch);
            }
            "command" => {
                self.inspect_command(node, dir);
                self.walk_children(node, dir);
            }
            _ => self.walk_children(node, dir),
        }
    }

    fn walk_children(&mut self, node: Node<'_>, dir: &mut DirState) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child, dir);
        }
    }

    fn inspect_command(&mut self, node: Node<'_>, dir: &mut DirState) {
        let nodes: Vec<Node<'_>> = node
            .named_children(&mut node.walk())
            .filter(|c| {
                !matches!(
                    c.kind(),
                    "variable_assignment" | "file_redirect" | "comment"
                )
            })
            .collect();
        let (args, cmd_dir) = words::skip_command_wrappers(self.script, &nodes, dir.clone());
        let Some(&cmd) = args.first() else { return };
        let Some(name) = words::decode_static(self.script, cmd) else {
            return;
        };
        if name == "cd" {
            if let Some(target) = words::parse_cd_target(self.script, &args[1..]) {
                *dir = dir.clone().step(&target);
            }
            return;
        }
        if name.rsplit('/').next().unwrap_or(&name) == "gh" {
            argv::inspect_gh_command(self.env, self.script, node, &args[1..], self.diagnostics);
            return;
        }
        self.handle_shell_invocation(&name, &args[1..], cmd_dir);
    }

    fn handle_shell_invocation(&mut self, name: &str, args: &[Node<'_>], cmd_dir: DirState) {
        match words::parse_shell_invocation(self.script, name, args) {
            Some(words::ShellInvocation::Inline { source, row }) => {
                if self.depth >= MAX_NESTED_DEPTH {
                    if find_gh_api_line(&source).is_some() {
                        let f = unanalyzable_finding(
                            self.env.rel,
                            self.env.base_line + row,
                            "nested shell -c command exceeds maximum depth",
                        );
                        self.diagnostics.unanalyzable(self.env.policy, f);
                    }
                    return;
                }
                let nested = ScanEnv {
                    base_line: self.env.base_line + row,
                    ..*self.env
                };
                check_script(
                    &nested,
                    &source,
                    cmd_dir,
                    self.depth + 1,
                    self.diagnostics,
                    self.invoked,
                );
            }
            Some(words::ShellInvocation::Script(token)) => {
                if let DirState::Relative(dir) = cmd_dir {
                    self.invoked.push(InvokedScript { dir, token });
                }
            }
            None => {}
        }
    }
}
