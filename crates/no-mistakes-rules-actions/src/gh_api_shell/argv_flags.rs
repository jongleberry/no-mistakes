//! Flag parsing and explicit `--method` checks for `gh api` shell arguments.

use super::argv_risk::is_graphql_endpoint;
use super::shell::ScanEnv;
use super::words::decode_static;
use super::{method_finding, unanalyzable_finding};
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
const FIELD_FLAGS: &[&str] = &["-f", "-F", "--field", "--raw-field"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MethodState {
    Missing,
    Valid,
    Invalid,
    Dynamic,
}

pub(super) fn consume_flag(
    script: &str,
    args: &[Node<'_>],
    i: usize,
    text: &str,
    has_field: &mut bool,
    method: &mut MethodState,
) -> Option<usize> {
    if VALUE_FLAGS.contains(&text) {
        if FIELD_FLAGS.contains(&text) {
            *has_field = true;
        } else if matches!(text, "-X" | "--method") {
            *method = match args.get(i + 1).and_then(|&n| decode_static(script, n)) {
                Some(val) => classify_method(&val),
                None => MethodState::Dynamic,
            };
        }
        return Some(2);
    }
    if SWITCHES.contains(&text) {
        return Some(1);
    }
    if let Some((flag, val)) = text.split_once('=') {
        if VALUE_FLAGS.contains(&flag) {
            if FIELD_FLAGS.contains(&flag) {
                *has_field = true;
            } else if flag == "--method" {
                *method = classify_method(val);
            }
            return Some(1);
        }
    }
    if text.len() > 2 && matches!(&text[..2], "-X" | "-f" | "-F" | "-q" | "-t" | "-H") {
        match &text[..2] {
            "-f" | "-F" => *has_field = true,
            "-X" => *method = classify_method(&text[2..]),
            _ => {}
        }
        return Some(1);
    }
    None
}

fn classify_method(val: &str) -> MethodState {
    if !val.is_empty() && val.bytes().all(|b| b.is_ascii_alphabetic()) {
        MethodState::Valid
    } else {
        MethodState::Invalid
    }
}

pub(super) fn check_field_method(
    env: &ScanEnv<'_>,
    script: &str,
    endpoint: Option<Node<'_>>,
    method: MethodState,
    line: usize,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if method == MethodState::Valid {
        return;
    }
    match endpoint.and_then(|n| is_graphql_endpoint(script, n)) {
        Some(true) => {}
        Some(false) if matches!(method, MethodState::Missing | MethodState::Invalid) => {
            diagnostics
                .findings
                .push(method_finding(env.rel, line, env.place, env.messages));
        }
        Some(false) => {
            let f = unanalyzable_finding(
                env.rel,
                line,
                "cannot prove whether an explicit `--method` is passed with `gh api` field flags",
            );
            diagnostics.unanalyzable(env.policy, f);
        }
        None => {
            let f = unanalyzable_finding(
                env.rel,
                line,
                "cannot prove whether `gh api` with field flags targets `graphql` or sets `--method`",
            );
            diagnostics.unanalyzable(env.policy, f);
        }
    }
}
