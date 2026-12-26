//! `gh api` shell argument inspection for unquoted path characters and missing `--method`.

use super::argv_flags::{check_field_method, consume_flag, MethodState};
use super::argv_risk::{node_risk, Risk};
use super::shell::ScanEnv;
use super::words::{can_expand_to_multiple_args, decode_static, node_text, split_word_prefix};
use super::{quoting_finding, unanalyzable_finding};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use tree_sitter::Node;

const MULTI_ARG_DETAIL: &str =
    "shell expansion in `gh api` arguments can expand into additional flags";

pub(super) fn inspect_gh_command(
    env: &ScanEnv<'_>,
    script: &str,
    command_node: Node<'_>,
    args: &[Node<'_>],
    diagnostics: &mut AnalysisDiagnostics,
) {
    let Some(&sub) = args.first() else { return };
    if decode_static(script, sub).as_deref() != Some("api") {
        return;
    }
    let cmd_line = env.base_line + command_node.start_position().row;
    let mut i = 1;
    let mut after_dash = false;
    let mut endpoint: Option<Node<'_>> = None;
    let mut has_field = false;
    let mut method = MethodState::Missing;
    let mut uncertain: Option<(usize, String)> = None;
    while let Some(&node) = args.get(i) {
        let line = env.base_line + node.start_position().row;
        let parts = split_word_prefix(script, node);
        let multi_arg = can_expand_to_multiple_args(script, node);
        if !after_dash && !parts.is_dynamic && parts.prefix == "--" {
            after_dash = true;
            i += 1;
            continue;
        }
        if !after_dash && parts.prefix.starts_with('-') && (parts.is_dynamic || parts.prefix != "-")
        {
            if let Some((step, value_multi)) =
                consume_flag(script, args, i, &parts, &mut has_field, &mut method)
            {
                if (multi_arg || value_multi) && uncertain.is_none() {
                    uncertain = Some((line, MULTI_ARG_DETAIL.to_owned()));
                }
                i += step;
                continue;
            }
            if uncertain.is_none() {
                let label = if parts.is_dynamic {
                    node_text(script, node)
                } else {
                    &parts.prefix
                };
                uncertain = Some((
                    line,
                    format!(
                        "unknown or clustered `gh api` flag `{label}` cannot be checked statically"
                    ),
                ));
            }
            i += 1;
            continue;
        }
        let mut reported_endpoint = false;
        if endpoint.is_none() {
            reported_endpoint = report_endpoint_risk(env, script, node, line, diagnostics);
            endpoint = Some(node);
        }
        if multi_arg && !after_dash && !reported_endpoint && uncertain.is_none() {
            uncertain = Some((line, MULTI_ARG_DETAIL.to_owned()));
        }
        i += 1;
    }
    if method != MethodState::Valid {
        if let Some((u_line, detail)) = uncertain {
            diagnostics.unanalyzable(
                env.policy,
                unanalyzable_finding(env.rel, u_line, &detail, env.messages.rule_message),
            );
        } else if has_field {
            check_field_method(env, script, endpoint, method, cmd_line, diagnostics);
        }
    }
}

fn report_endpoint_risk(
    env: &ScanEnv<'_>,
    script: &str,
    node: Node<'_>,
    line: usize,
    diagnostics: &mut AnalysisDiagnostics,
) -> bool {
    match node_risk(script, node) {
        Risk::Unsafe(ch) => {
            diagnostics
                .findings
                .push(quoting_finding(env.rel, line, env.place, ch, env.messages));
            true
        }
        Risk::Unanalyzable(reason) => {
            diagnostics.unanalyzable(
                env.policy,
                unanalyzable_finding(env.rel, line, reason, env.messages.rule_message),
            );
            true
        }
        Risk::Clean if !is_quoted_node(node) && has_adjacent_ampersand(node) => {
            diagnostics
                .findings
                .push(quoting_finding(env.rel, line, env.place, '&', env.messages));
            true
        }
        Risk::Clean => false,
    }
}

fn is_quoted_node(node: Node<'_>) -> bool {
    matches!(node.kind(), "raw_string" | "ansi_c_string" | "string")
}

/// Whether `&` follows the endpoint with no space, at any level of the tree
/// that ends with it (the command, a redirect, a list).
fn has_adjacent_ampersand(endpoint: Node<'_>) -> bool {
    let end = endpoint.end_byte();
    std::iter::successors(Some(endpoint), Node::parent)
        .take_while(|node| node.end_byte() == end)
        .any(|node| {
            node.next_sibling()
                .is_some_and(|next| next.kind() == "&" && next.start_byte() == end)
        })
}
