//! Exact source matching for `requireWrapper.except` operands referencing
//! runner-supplied `$GITHUB_WORKSPACE` or `$GITHUB_ACTION_PATH` variables.

use super::words::Words;
use crate::download_integrity::words::Word;
use crate::run_command_policy::matcher::{self, MatchOutcome};
use crate::run_command_policy::options::CompiledPolicy;
use tree_sitter::Node;

mod assigned;
#[cfg(test)]
mod tests;

pub(super) use assigned::assigned_in_tree;

pub(super) const RUNNER_VARS: &[(&str, &str)] = &[
    ("$GITHUB_WORKSPACE", "GITHUB_WORKSPACE"),
    ("${GITHUB_WORKSPACE}", "GITHUB_WORKSPACE"),
    ("$GITHUB_ACTION_PATH", "GITHUB_ACTION_PATH"),
    ("${GITHUB_ACTION_PATH}", "GITHUB_ACTION_PATH"),
];

const EXPANDED: &[char] = &['*', '?', '[', ']', '{', '}', '(', ')'];

pub(super) enum ExceptMatch {
    Matched,
    DynamicSubcommand(String),
    NoMatch,
}

/// The runner variable named by `token` when `token` is eligible for exact
/// source matching, or `None` otherwise.
pub(super) fn entry_var(token: &str) -> Option<&'static str> {
    let (prefix, var) = RUNNER_VARS
        .iter()
        .find(|(prefix, _)| token.starts_with(prefix))?;
    let rest = &token[prefix.len()..];
    if !rest.is_empty() && !rest.starts_with('/') {
        return None;
    }
    if rest.contains(['$', '`']) || rest.contains("${{") {
        return None;
    }
    if rest.split('/').any(|segment| segment == "..") {
        return None;
    }
    Some(var)
}

pub(super) fn uses_runner_var(except: &[CompiledPolicy]) -> bool {
    except
        .iter()
        .any(|entry| entry.command[1..].iter().any(|t| entry_var(t).is_some()))
}

/// Safe exact source text for a double-quoted or concatenated operand whose
/// only expansions are unsplit allowed runner-variable references.
pub(super) fn operand_source(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "string" => string_source(node, source),
        "concatenation" => {
            let mut cursor = node.walk();
            let mut out = String::new();
            for child in node.children(&mut cursor) {
                out.push_str(&concat_part(child, source)?);
            }
            Some(out)
        }
        _ => None,
    }
}

fn concat_part(node: Node<'_>, source: &str) -> Option<String> {
    let text = &source[node.byte_range()];
    if text.contains("${{") {
        return None;
    }
    match node.kind() {
        "string" => string_source(node, source),
        "raw_string" => Some(text.strip_prefix('\'')?.strip_suffix('\'')?.to_string()),
        "word" | "number" => {
            if text.contains(['$', '`']) || text.contains(EXPANDED) {
                return None;
            }
            Some(super::words::unescape(text, |_| true))
        }
        _ => None,
    }
}

fn string_source(node: Node<'_>, source: &str) -> Option<String> {
    if source[node.byte_range()].contains("${{") {
        return None;
    }
    let mut cursor = node.walk();
    let mut out = String::new();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "\"" => {}
            "string_content" => {
                let chunk = super::words::unescape_quoted(&source[child.byte_range()]);
                if chunk.contains(['$', '`']) {
                    return None;
                }
                out.push_str(&chunk);
            }
            "simple_expansion" | "expansion" => {
                let raw = &source[child.byte_range()];
                if !RUNNER_VARS.iter().any(|(prefix, _)| *prefix == raw) {
                    return None;
                }
                out.push_str(raw);
            }
            _ => return None,
        }
    }
    Some(out)
}

pub(super) fn match_except(
    words: &[Word],
    cmd_at: usize,
    parsed: &Words,
    entry: &CompiledPolicy,
    assigned: impl Fn(&str) -> bool,
) -> ExceptMatch {
    if !entry.command[1..].iter().any(|t| entry_var(t).is_some()) {
        return match matcher::match_command(words, cmd_at, parsed.dynamic[cmd_at], entry) {
            MatchOutcome::Matched(_) => ExceptMatch::Matched,
            MatchOutcome::DynamicSubcommand { token, .. } => ExceptMatch::DynamicSubcommand(token),
            MatchOutcome::NoMatch => ExceptMatch::NoMatch,
        };
    }
    if matcher::command_name(&words[cmd_at]) != entry.command[0] {
        return ExceptMatch::NoMatch;
    }
    let mut idx = cmd_at + 1;
    let mut sub_idx = 1;
    while idx < words.len() && sub_idx < entry.command.len() {
        let word = &words[idx];
        if word.text == "--" {
            return ExceptMatch::NoMatch;
        }
        if matcher::is_option_token(&word.text) {
            idx += 1;
            continue;
        }
        let expected = &entry.command[sub_idx];
        if let Some(var) = entry_var(expected) {
            if !parsed.dynamic[idx] {
                return ExceptMatch::NoMatch;
            }
            if assigned(var) || parsed.runner_operand(idx) != Some(expected.as_str()) {
                return ExceptMatch::DynamicSubcommand(word.text.clone());
            }
        } else if parsed.dynamic[idx] {
            return ExceptMatch::DynamicSubcommand(word.text.clone());
        } else if word.text != *expected {
            return ExceptMatch::NoMatch;
        }
        sub_idx += 1;
        idx += 1;
    }
    if sub_idx < entry.command.len() {
        ExceptMatch::NoMatch
    } else {
        ExceptMatch::Matched
    }
}
