use super::findings::unresolved;
use super::options::CompiledOptions;
use super::secret_expr::mask_github_expressions;
use super::shell_args::{docker_build_args, skip_wrappers, unquote};
use super::shell_docker::scan_docker_build_args;
use super::shell_invoke::{handle_shell_invocation, parse_cd_target, DirState, InvokedScript};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use tree_sitter::{Node, Parser};

pub(super) struct ShellScanCtx<'a> {
    pub(super) rel: &'a str,
    pub(super) base_line: usize,
    pub(super) fixed_target: Option<&'a str>,
    pub(super) policy: Unanalyzable,
    pub(super) options: &'a CompiledOptions,
}

impl ShellScanCtx<'_> {
    pub(super) fn report_unresolved(
        &self,
        line: usize,
        reason: &str,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        diagnostics.unanalyzable(
            self.policy,
            unresolved(
                self.rel,
                line,
                self.fixed_target.unwrap_or("unanalyzable"),
                reason,
            ),
        );
    }
}

pub fn check_shell_source(
    rel: &str,
    script: &str,
    policy: Unanalyzable,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    if options.is_inactive() {
        return diagnostics;
    }
    check_script_into(rel, script, 1, None, policy, options, &mut diagnostics);
    diagnostics
}

pub(crate) fn check_script_into(
    rel: &str,
    script: &str,
    base_line: usize,
    fixed_target: Option<&str>,
    policy: Unanalyzable,
    options: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) -> Vec<InvokedScript> {
    let mut invoked = Vec::new();
    let ctx = ShellScanCtx {
        rel,
        base_line,
        fixed_target,
        policy,
        options,
    };
    check_script_with_dir(&ctx, script, DirState::root(), 0, diagnostics, &mut invoked);
    invoked
}

pub(super) fn check_script_with_dir(
    ctx: &ShellScanCtx<'_>,
    script: &str,
    initial_dir: DirState,
    depth: usize,
    diagnostics: &mut AnalysisDiagnostics,
    invoked: &mut Vec<InvokedScript>,
) {
    let Some(masked) = mask_github_expressions(script) else {
        ctx.report_unresolved(
            ctx.base_line,
            "unclosed `${{` expression in shell script",
            diagnostics,
        );
        return;
    };
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let Some(tree) = parser.parse(&masked, None) else {
        ctx.report_unresolved(ctx.base_line, "failed to parse shell script", diagnostics);
        return;
    };
    let root = tree.root_node();
    if root.has_error() {
        let line = ctx.base_line + first_error_row(root).unwrap_or(0);
        ctx.report_unresolved(line, "shell script contains a syntax error", diagnostics);
        return;
    }
    let mut dir = initial_dir;
    walk_node(ctx, script, root, &mut dir, depth, diagnostics, invoked);
}

fn walk_node(
    ctx: &ShellScanCtx<'_>,
    script: &str,
    node: Node<'_>,
    dir: &mut DirState,
    depth: usize,
    diagnostics: &mut AnalysisDiagnostics,
    invoked: &mut Vec<InvokedScript>,
) {
    let mut sub_dir;
    let active_dir = if matches!(node.kind(), "subshell" | "command_substitution") {
        sub_dir = dir.clone();
        &mut sub_dir
    } else {
        if node.kind() == "command" {
            inspect_command(ctx, script, node, dir, depth, diagnostics, invoked);
        }
        dir
    };
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_node(ctx, script, child, active_dir, depth, diagnostics, invoked);
    }
}

fn inspect_command(
    ctx: &ShellScanCtx<'_>,
    script: &str,
    node: Node<'_>,
    dir: &mut DirState,
    depth: usize,
    diagnostics: &mut AnalysisDiagnostics,
    invoked: &mut Vec<InvokedScript>,
) {
    let mut words = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if !matches!(child.kind(), "variable_assignment" | "file_redirect") {
            words.push((&script[child.byte_range()], child.start_position().row));
        }
    }
    if let Some(target) = parse_cd_target(&words) {
        *dir = dir.clone().step(target);
        return;
    }
    let (words, cmd_dir) = skip_wrappers(&words, dir.clone());
    let Some(&(cmd, cmd_row)) = words.first() else {
        return;
    };
    let cmd_base = unquote(cmd).rsplit('/').next().unwrap_or(cmd);
    if cmd_base != "docker" {
        handle_shell_invocation(ctx, words, cmd_dir, cmd_row, depth, diagnostics, invoked);
        return;
    }
    if let Some((subcommand, args)) = docker_build_args(&words[1..]) {
        scan_docker_build_args(ctx, subcommand, args, diagnostics);
    }
}

fn first_error_row(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.has_error() {
            if let Some(row) = first_error_row(child) {
                return Some(row);
            }
        }
    }
    None
}
