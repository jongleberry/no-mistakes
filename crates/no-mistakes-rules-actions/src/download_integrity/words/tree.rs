use super::{Command, HeredocBody, Parse, Word};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use std::ops::Range;
use tree_sitter::{Node, Parser};

mod heredoc;
mod statements;
#[cfg(test)]
mod tests;
mod walk;
mod word;

/// Parses a Bourne shell script with `tree-sitter-bash`, falling back to the
/// hand scanner when GitHub expressions are unclosed or the tree has errors.
pub(super) fn parse_ordered(script: &str, strict: bool, collect_skips: bool) -> Parse {
    let Some(tree) = mask_github_expressions(script).and_then(|masked| parse_tree(&masked)) else {
        return super::parse_ordered(script, strict, collect_skips);
    };
    let mut walker = Walker::new(script);
    walker.walk(tree.root_node(), false, false);
    walker
        .finish()
        .unwrap_or_else(|| super::parse_ordered(script, strict, collect_skips))
}

fn parse_tree(source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let tree = parser.parse(source, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

pub(super) struct Walker<'a> {
    pub(super) script: &'a str,
    char_offsets: Option<Vec<usize>>,
    commands: Vec<Command>,
    substitutions: Vec<(usize, usize, String)>,
    process_substitutions: Vec<usize>,
    heredoc_ranges: Vec<Range<usize>>,
    heredoc_bodies: Vec<HeredocBody>,
    unread_heredoc_substitution: Option<usize>,
    pub(super) unsupported: bool,
}

impl<'a> Walker<'a> {
    fn new(script: &'a str) -> Self {
        let char_offsets =
            (!script.is_ascii()).then(|| script.char_indices().map(|(offset, _)| offset).collect());
        Self {
            script,
            char_offsets,
            commands: Vec::new(),
            substitutions: Vec::new(),
            process_substitutions: Vec::new(),
            heredoc_ranges: Vec::new(),
            heredoc_bodies: Vec::new(),
            unread_heredoc_substitution: None,
            unsupported: false,
        }
    }

    fn finish(self) -> Option<Parse> {
        (!self.unsupported).then_some(Parse {
            commands: self.commands,
            unterminated_heredoc: false,
            unterminated_quote: false,
            unterminated_substitution: false,
            substitutions: self.substitutions,
            process_substitutions: self.process_substitutions,
            skip_lines: Vec::new(),
            heredoc_ranges: self.heredoc_ranges,
            heredoc_bodies: self.heredoc_bodies,
            arithmetic_ranges: Vec::new(),
            unread_heredoc_substitution: self.unread_heredoc_substitution,
        })
    }

    pub(super) fn char_offset(&self, byte: usize) -> usize {
        self.char_offsets
            .as_ref()
            .map_or(byte, |offsets| offsets.partition_point(|at| *at < byte))
    }

    pub(super) fn record_substitution(&mut self, node: Node<'_>, process: bool) {
        if let Some(body) = substitution_body(&self.script[node.byte_range()]) {
            let line = node.start_position().row + 1;
            let offset = self.char_offset(node.start_byte());
            if process {
                self.process_substitutions.push(offset);
            }
            self.substitutions.push((line, offset, body));
        }
    }

    pub(super) fn push_substitution(&mut self, line: usize, offset: usize, body: String) {
        self.substitutions.push((line, offset, body));
    }

    pub(super) fn record_unread_heredoc(&mut self, line: usize) {
        self.unread_heredoc_substitution.get_or_insert(line);
    }

    pub(super) fn record_heredoc(&mut self, range: Range<usize>, quoted: bool) {
        self.heredoc_ranges.push(range.clone());
        self.heredoc_bodies.push(HeredocBody { range, quoted });
    }

    pub(super) fn push_command(
        &mut self,
        node: Node<'_>,
        words: Vec<Word>,
        dynamic: bool,
        pipeline: bool,
        pipes_to_next: bool,
    ) {
        self.commands.push(Command {
            anchor: self.char_offset(node.start_byte()),
            dynamic,
            pipeline,
            pipes_to_next,
            words,
        });
    }
}

pub(super) fn plain_word(script: &str, node: Node<'_>) -> Word {
    plain_word_text(&script[node.byte_range()], node.start_position().row + 1)
}

pub(super) fn plain_word_text(text: &str, line: usize) -> Word {
    Word {
        text: text.to_owned(),
        line,
        expansion_may_split: false,
        quoted_expansion: None,
        bare_expansion: None,
        parameter_expansions: Vec::new(),
        header: false,
        quotes: Default::default(),
    }
}

fn substitution_body(raw: &str) -> Option<String> {
    if raw.starts_with('`') && raw.ends_with('`') && raw.len() >= 2 {
        return Some(unescape_backticks(&raw[1..raw.len() - 1]));
    }
    raw.strip_prefix("$(")
        .or_else(|| raw.strip_prefix("<("))
        .or_else(|| raw.strip_prefix(">("))
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::to_owned)
}

fn unescape_backticks(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                if !matches!(next, '$' | '`' | '\\') {
                    out.push('\\');
                }
                out.push(next);
                continue;
            }
        }
        out.push(ch);
    }
    out
}
