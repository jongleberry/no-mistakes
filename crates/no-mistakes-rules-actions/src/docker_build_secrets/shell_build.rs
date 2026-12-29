use super::env_bindings::EnvBindings;
use super::findings::unresolved;
use super::options::CompiledOptions;
use super::secret_expr::mask_github_expressions;
use super::shell_invoke::{DirState, InvokedScript};
use super::shell_walk::constants::ScriptOrigin;
use super::shell_walk::ShellWalker;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use tree_sitter::{Node, Parser};

pub(super) struct ShellScanCtx<'a> {
    pub(super) rel: &'a str,
    pub(super) base_line: usize,
    pub(super) fixed_target: Option<&'a str>,
    pub(super) script_origin: Option<ScriptOrigin<'a>>,
    pub(super) policy: Unanalyzable,
    pub(super) options: &'a CompiledOptions,
    pub(super) env: &'a EnvBindings,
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
    let ctx = ShellScanCtx {
        rel,
        base_line: 1,
        fixed_target: None,
        script_origin: None,
        policy,
        options,
        env: &EnvBindings::default(),
    };
    check_script_into(&ctx, script, &mut diagnostics);
    diagnostics
}

pub(super) fn check_script_into(
    ctx: &ShellScanCtx<'_>,
    script: &str,
    diagnostics: &mut AnalysisDiagnostics,
) -> Vec<InvokedScript> {
    let mut invoked = Vec::new();
    check_script_with_dir(ctx, script, DirState::root(), 0, diagnostics, &mut invoked);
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
    if let Some(row) = first_error_row(root, &masked) {
        let line = ctx.base_line + row;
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
        directory: super::shell_walk::constants::directory(root, script, ctx.script_origin),
        root,
        assignments: super::shell_walk::variables::assignments(root),
        cd_functions: std::collections::BTreeSet::new(),
    }
    .walk(root, &mut dir);
}

fn first_error_row(node: Node<'_>, source: &str) -> Option<usize> {
    if node.is_error() && arithmetic_base(node, source) {
        return None;
    }
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.has_error() {
            if let Some(row) = first_error_row(child, source) {
                return Some(row);
            }
        }
    }
    None
}

// Tree-sitter splits 10#$1 into an ERROR containing just "10#" and a
// separate parameter expansion. Keep walking the expansion and its siblings.
fn arithmetic_base(node: Node<'_>, source: &str) -> bool {
    let base = source[node.byte_range()].strip_suffix('#');
    if !matches!(base.and_then(|n| n.parse::<u8>().ok()), Some(2..=64))
        || !source[node.end_byte()..].starts_with('$')
    {
        return false;
    }
    let enclosing = std::iter::successors(node.parent(), Node::parent).find(|node| {
        !matches!(
            node.kind(),
            "binary_expression"
                | "unary_expression"
                | "parenthesized_expression"
                | "ternary_expression"
        )
    });
    enclosing.is_some_and(|node| {
        node.kind() == "arithmetic_expansion"
            || (node.kind() == "variable_assignment"
                && node
                    .parent()
                    .is_some_and(|p| p.kind() == "c_style_for_statement"))
            || (node.kind() == "compound_statement" && source[node.byte_range()].starts_with("(("))
    })
}
