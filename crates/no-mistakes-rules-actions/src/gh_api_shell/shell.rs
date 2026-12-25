//! `tree-sitter-bash` AST walker for `gh api` commands.

use super::{
    argv, find_gh_api_line, redirect_words, unanalyzable_finding, words, ShellMessageConfig,
};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use tree_sitter::{Node, Parser};

pub(super) struct ScanEnv<'a> {
    pub(super) rel: &'a str,
    pub(super) base_line: usize,
    pub(super) place: Option<&'a str>,
    pub(super) policy: Unanalyzable,
    pub(super) messages: ShellMessageConfig<'a>,
}

pub(super) fn check_script(env: &ScanEnv<'_>, script: &str, diagnostics: &mut AnalysisDiagnostics) {
    let Some(masked) = mask_github_expressions(script) else {
        if find_gh_api_line(script).is_some() {
            let f = unanalyzable_finding(
                env.rel,
                env.base_line,
                "unclosed `${{` expression in shell script",
                env.messages.rule_message,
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
            let f = unanalyzable_finding(
                env.rel,
                env.base_line,
                "failed to parse shell script",
                env.messages.rule_message,
            );
            diagnostics.unanalyzable(env.policy, f);
        }
        return;
    };
    let root = tree.root_node();
    if root.has_error() {
        if find_gh_api_line(script).is_some() {
            let line = env.base_line + first_error_row(root).unwrap_or(0);
            let f = unanalyzable_finding(
                env.rel,
                line,
                "shell script contains a syntax error",
                env.messages.rule_message,
            );
            diagnostics.unanalyzable(env.policy, f);
        }
        return;
    }
    walk(env, script, root, diagnostics);
}

fn walk(env: &ScanEnv<'_>, script: &str, node: Node<'_>, diagnostics: &mut AnalysisDiagnostics) {
    if node.kind() == "command" {
        let nodes = redirect_words::command_words(node);
        let args = words::skip_command_prefixes(script, &nodes);
        if let Some(name) = args
            .first()
            .and_then(|&cmd| words::decode_static(script, cmd))
        {
            let base = name.rsplit(['/', '\\']).next().unwrap_or(&name);
            let clean = base
                .strip_suffix(".exe")
                .or_else(|| base.strip_suffix(".EXE"))
                .unwrap_or(base);
            if clean == "gh" {
                argv::inspect_gh_command(env, script, node, &args[1..], diagnostics);
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(env, script, child, diagnostics);
    }
}

fn first_error_row(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row);
    }
    let mut cursor = node.walk();
    let row = node
        .children(&mut cursor)
        .filter(|c| c.has_error())
        .find_map(first_error_row);
    row
}
