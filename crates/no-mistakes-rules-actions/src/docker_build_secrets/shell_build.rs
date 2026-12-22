use super::findings::unresolved;
use super::options::CompiledOptions;
use super::secret_expr::mask_github_expressions;
use super::shell_invoke::{DirState, InvokedScript};
use super::shell_walk::ShellWalker;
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
    ShellWalker {
        ctx,
        script,
        depth,
        diagnostics,
        invoked,
        directory: super::shell_walk::constants::directory(root, script),
        cd_functions: std::collections::BTreeSet::new(),
    }
    .walk(root, &mut dir);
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
