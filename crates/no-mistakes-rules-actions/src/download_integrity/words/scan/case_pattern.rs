//! `case` patterns, which `tree-sitter-bash` finds: `a)`, `(a|b)`, `*)`.
//!
//! A pattern runs nothing. Its `(` and `|` separate words, and its `)` ends the
//! command before the branch's first one. Only its words that expand something
//! are kept, marked like a header, so that what they read is still seen and a
//! pattern such as `done` is never taken for the keyword.

use super::Scan;
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use crate::download_integrity::words::flush_command;
use tree_sitter::{Node, Parser};

/// Each pattern as the character offsets of its first character and its `)`,
/// in source order.
pub(crate) fn patterns(script: &str) -> Vec<(usize, usize)> {
    if !script.contains("case") || !script.contains("esac") {
        return Vec::new();
    }
    // GitHub substitutes `${{ }}` before Bash reads the script. The mask keeps
    // every byte offset.
    let masked = mask_github_expressions(script);
    let mut parser = Parser::new();
    let language = parser.set_language(&tree_sitter_bash::LANGUAGE.into());
    let Some(tree) = language
        .ok()
        .and_then(|()| parser.parse(masked.as_deref().unwrap_or(script), None))
    else {
        return Vec::new();
    };
    let mut bytes = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        bytes.extend(pattern(node));
        pending.extend(node.named_children(&mut node.walk()));
    }
    bytes.sort_unstable();
    let mut offsets = script.char_indices().map(|(byte, _)| byte).enumerate();
    let mut char_at = |wanted| {
        offsets
            .find(|&(_, byte)| byte == wanted)
            .map(|(offset, _)| offset)
    };
    bytes
        .into_iter()
        .filter_map(|(start, close)| Some((char_at(start)?, char_at(close)?)))
        .collect()
}

/// The bytes of a `case` item's pattern. An error in the branch's commands
/// leaves the pattern readable; one in the pattern does not.
fn pattern(node: Node<'_>) -> Option<(usize, usize)> {
    if node.kind() != "case_item" {
        return None;
    }
    for child in node.children(&mut node.walk()) {
        if child.has_error() || child.is_missing() {
            return None;
        }
        if child.kind() == ")" {
            return Some((node.start_byte(), child.start_byte()));
        }
    }
    None
}

impl Scan<'_> {
    /// Returns whether `ch` was read here, as the punctuation of a pattern.
    pub(super) fn pattern_punctuation(&mut self, ch: char) -> bool {
        let Some((_, close)) = self.pattern_at(self.index) else {
            return false;
        };
        if self.index == close {
            self.flush_word();
            self.redirect_operand = false;
            let wordless_stage = std::mem::take(&mut self.wordless_stage);
            flush_command(&mut self.current, &mut self.commands, wordless_stage);
            self.current.pipeline = false;
            self.current.anchor = self.index + 1;
        } else {
            let newline = ch == '\n' && self.pending.is_empty();
            if !newline && (!matches!(ch, '(' | '|' | ')') || self.escaped()) {
                return false;
            }
            self.flush_word();
            self.line += usize::from(newline);
        }
        self.index += 1;
        true
    }

    /// Whether the word ending here is part of a pattern. The word before a
    /// pattern can end where the pattern starts, as in `in(a)`.
    pub(super) fn in_pattern(&self) -> bool {
        self.pattern_at(self.index)
            .is_some_and(|(start, _)| start < self.index)
    }

    fn pattern_at(&self, index: usize) -> Option<(usize, usize)> {
        let next = self.patterns.partition_point(|&(_, close)| close < index);
        self.patterns
            .get(next)
            .copied()
            .filter(|&(start, _)| start <= index)
    }
}
