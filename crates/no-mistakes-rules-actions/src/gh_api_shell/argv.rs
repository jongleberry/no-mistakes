//! `gh api` shell argument inspection for unquoted path characters and missing `--method`.

use super::argv_flags::{check_field_method, consume_flag, MethodState};
use super::argv_risk::{node_risk, starts_with_static_non_flag, Risk};
use super::shell::ScanEnv;
use super::words::decode_static;
use super::{quoting_finding, unanalyzable_finding};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use tree_sitter::Node;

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
    while i < args.len() {
        let node = args[i];
        let Some(text) = decode_static(script, node) else {
            if endpoint.is_none() {
                let line = env.base_line + node.start_position().row;
                let maybe_flag =
                    !after_dash && i + 1 < args.len() && !starts_with_static_non_flag(script, node);
                let reported_unanalyzable = report_endpoint_risk(
                    env,
                    script,
                    command_node,
                    node,
                    line,
                    maybe_flag,
                    diagnostics,
                );
                if maybe_flag && reported_unanalyzable {
                    return;
                }
                endpoint = Some(node);
            }
            i += 1;
            continue;
        };
        if !after_dash && text == "--" {
            after_dash = true;
            i += 1;
            continue;
        }
        if !after_dash && text.starts_with('-') && text != "-" {
            if let Some(step) = consume_flag(script, args, i, &text, &mut has_field, &mut method) {
                i += step;
                continue;
            }
            if endpoint.is_none() {
                let line = env.base_line + node.start_position().row;
                let detail =
                    format!("unknown `gh api` flag `{text}` leaves endpoint position uncertain");
                diagnostics.unanalyzable(env.policy, unanalyzable_finding(env.rel, line, &detail));
                return;
            }
            i += 1;
            continue;
        }
        if endpoint.is_none() {
            let line = env.base_line + node.start_position().row;
            report_endpoint_risk(env, script, command_node, node, line, false, diagnostics);
            endpoint = Some(node);
        }
        i += 1;
    }
    if has_field {
        check_field_method(env, script, endpoint, method, cmd_line, diagnostics);
    }
}

fn report_endpoint_risk(
    env: &ScanEnv<'_>,
    script: &str,
    command_node: Node<'_>,
    node: Node<'_>,
    line: usize,
    maybe_flag: bool,
    diagnostics: &mut AnalysisDiagnostics,
) -> bool {
    match node_risk(script, node) {
        Risk::Unsafe(ch) => {
            diagnostics
                .findings
                .push(quoting_finding(env.rel, line, env.place, ch, env.messages));
            false
        }
        Risk::Unanalyzable(reason) => {
            diagnostics.unanalyzable(env.policy, unanalyzable_finding(env.rel, line, reason));
            true
        }
        Risk::Clean if maybe_flag => {
            diagnostics.unanalyzable(
                env.policy,
                unanalyzable_finding(
                    env.rel,
                    line,
                    "dynamic element before `gh api` endpoint leaves path position uncertain",
                ),
            );
            true
        }
        Risk::Clean if !is_quoted_node(node) && has_adjacent_ampersand(command_node, node) => {
            diagnostics
                .findings
                .push(quoting_finding(env.rel, line, env.place, '&', env.messages));
            false
        }
        Risk::Clean => false,
    }
}

fn is_quoted_node(node: Node<'_>) -> bool {
    matches!(node.kind(), "raw_string" | "ansi_c_string" | "string")
}

fn has_adjacent_ampersand(command_node: Node<'_>, endpoint_node: Node<'_>) -> bool {
    let mut current = Some(command_node);
    while let Some(node) = current {
        if let Some(sibling) = node.next_sibling() {
            if sibling.kind() == "&" && sibling.start_byte() == endpoint_node.end_byte() {
                return true;
            }
        }
        current = node.parent().filter(|p| p.kind() == "redirected_statement");
    }
    false
}
