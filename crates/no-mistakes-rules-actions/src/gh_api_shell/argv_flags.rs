//! Flag parsing and explicit `--method` checks for `gh api` shell arguments.

use super::argv_risk::is_graphql_endpoint;
use super::shell::ScanEnv;
use super::words::{can_expand_to_multiple_args, decode_static, WordParts};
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
const SHORT_VALUE_FLAGS: &[&str] = &["-X", "-f", "-F", "-q", "-t", "-H"];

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
    parts: &WordParts,
    has_field: &mut bool,
    method: &mut MethodState,
) -> Option<(usize, bool)> {
    let prefix = parts.prefix.as_str();
    if !parts.is_dynamic && VALUE_FLAGS.contains(&prefix) {
        let next = args.get(i + 1).copied();
        let value_multi = next.is_some_and(|n| can_expand_to_multiple_args(script, n));
        if FIELD_FLAGS.contains(&prefix) {
            *has_field = true;
        } else if matches!(prefix, "-X" | "--method") {
            *method = match next {
                Some(n) => match decode_static(script, n) {
                    Some(val) => classify_method(&val),
                    None => MethodState::Dynamic,
                },
                None => MethodState::Invalid,
            };
        }
        return Some((2, value_multi));
    }
    if !parts.is_dynamic && SWITCHES.contains(&prefix) {
        return Some((1, false));
    }
    if let Some((flag, val)) = prefix.split_once('=') {
        if VALUE_FLAGS.contains(&flag) {
            if FIELD_FLAGS.contains(&flag) {
                *has_field = true;
            } else if matches!(flag, "-X" | "--method") {
                *method = if parts.is_dynamic {
                    MethodState::Dynamic
                } else {
                    classify_method(val)
                };
            }
            return Some((1, false));
        }
    }
    for short in SHORT_VALUE_FLAGS {
        if let Some(rest) = prefix.strip_prefix(short) {
            if !rest.is_empty() || parts.is_dynamic {
                match *short {
                    "-f" | "-F" => *has_field = true,
                    "-X" => {
                        *method = if parts.is_dynamic {
                            MethodState::Dynamic
                        } else {
                            classify_method(rest)
                        };
                    }
                    _ => {}
                }
                return Some((1, false));
            }
        }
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
                env.messages.rule_message,
            );
            diagnostics.unanalyzable(env.policy, f);
        }
        None => {
            let f = unanalyzable_finding(
                env.rel,
                line,
                "cannot prove whether `gh api` with field flags targets `graphql` or sets `--method`",
                env.messages.rule_message,
            );
            diagnostics.unanalyzable(env.policy, f);
        }
    }
}
