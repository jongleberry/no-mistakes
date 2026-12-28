//! Environment-file operands of `tee` pipeline stages.

use super::super::env_write_redirects::is_github_env;
use super::super::nested::executable;
use super::super::{consumer, stdin, Text};
use tree_sitter::Node;

#[cfg(test)]
mod tee_tests;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::shell_commands) enum TeeWrite {
    Original,
    Transformed,
}

/// Whether piped bytes can reach a `tee` environment-file operand unchanged.
pub(in crate::shell_commands) fn write(source: &Text, later: &[Node<'_>]) -> Option<TeeWrite> {
    let mut transformed = false;
    let mut transformed_write = false;
    for stage in later {
        if let Some(writes_environment) = tee_may_write_environment(source, *stage) {
            if writes_environment {
                if !transformed {
                    return Some(TeeWrite::Original);
                }
                transformed_write = true;
            }
            continue;
        }
        if consumer::passes_input_through(source, *stage) {
            continue;
        }
        transformed = true;
    }
    transformed_write.then_some(TeeWrite::Transformed)
}

fn tee_may_write_environment(source: &Text, stage: Node<'_>) -> Option<bool> {
    if stage.kind() != "command" {
        return None;
    }
    let words = stdin::words(source, stage);
    let index = executable(&words, 0)?;
    if words.get(index)?.base_name() != "tee" {
        return None;
    }
    let mut operands = false;
    let mut may_write = false;
    for word in &words[index + 1..] {
        let text = word.text();
        if !operands && text == "--" {
            operands = true;
            continue;
        }
        if !operands && word.literal && text.starts_with('-') && text != "-" {
            continue;
        }
        if is_github_env(text) || !word.literal {
            may_write = true;
        }
    }
    Some(may_write)
}
