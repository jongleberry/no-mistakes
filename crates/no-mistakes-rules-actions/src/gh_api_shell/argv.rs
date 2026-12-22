//! `gh api` shell argument inspection and unquoted metacharacter detection.

use super::argv_risk::{node_risk, Risk};
use super::shell::ScanEnv;
use super::words::decode_static;
use super::{quoting_finding, unanalyzable_finding};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use tree_sitter::Node;

const VALUE_FLAGS: &[&str] = &[
    "-X",
    "--method",
    "-f",
    "-F",
    "--field",
    "--raw-field",
    "-q",
    "--jq",
    "-t",
    "--template",
    "-H",
    "--header",
    "--hostname",
    "--input",
    "--preview",
    "--cache",
];
const SWITCHES: &[&str] = &[
    "--paginate",
    "--slurp",
    "--silent",
    "--verbose",
    "--include",
    "-i",
    "--help",
    "-h",
    "--exit-status",
];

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
    let mut i = 1;
    let mut after_dash = false;
    while i < args.len() {
        let node = args[i];
        let Some(text) = decode_static(script, node) else {
            let line = env.base_line + node.start_position().row;
            let maybe_flag = !after_dash && i + 1 < args.len();
            report_endpoint_risk(
                env,
                script,
                command_node,
                node,
                line,
                maybe_flag,
                diagnostics,
            );
            return;
        };
        if !after_dash && text == "--" {
            after_dash = true;
            i += 1;
            continue;
        }
        if !after_dash && text.starts_with('-') && text != "-" {
            if VALUE_FLAGS.contains(&text.as_str()) {
                i += 2;
                continue;
            }
            if SWITCHES.contains(&text.as_str())
                || is_attached_value_flag(&text)
                || text
                    .split_once('=')
                    .is_some_and(|(flag, _)| VALUE_FLAGS.contains(&flag))
            {
                i += 1;
                continue;
            }
            diagnostics.unanalyzable(
                env.policy,
                unanalyzable_finding(
                    env.rel,
                    env.base_line + node.start_position().row,
                    &format!("unknown `gh api` flag `{text}` leaves endpoint position uncertain"),
                ),
            );
            return;
        }
        let line = env.base_line + node.start_position().row;
        report_endpoint_risk(env, script, command_node, node, line, false, diagnostics);
        return;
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
) {
    match node_risk(script, node) {
        Risk::Unsafe(ch) => {
            diagnostics
                .findings
                .push(quoting_finding(env.rel, line, env.place, ch, env.messages));
        }
        Risk::Unanalyzable(reason) => {
            diagnostics.unanalyzable(env.policy, unanalyzable_finding(env.rel, line, reason));
        }
        Risk::Clean if maybe_flag => diagnostics.unanalyzable(
            env.policy,
            unanalyzable_finding(
                env.rel,
                line,
                "dynamic element before `gh api` endpoint leaves path position uncertain",
            ),
        ),
        Risk::Clean if !is_quoted_node(node) && has_adjacent_ampersand(command_node, node) => {
            diagnostics
                .findings
                .push(quoting_finding(env.rel, line, env.place, '&', env.messages));
        }
        Risk::Clean => {}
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

fn is_attached_value_flag(text: &str) -> bool {
    text.len() > 2 && matches!(&text[..2], "-X" | "-f" | "-F" | "-q" | "-t" | "-H")
}
