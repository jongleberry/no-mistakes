use super::{Command, HeredocBody, Parse, Word};
use crate::mask::mask_github_expressions;
use std::ops::Range;
use tree_sitter::{Node, Parser};

mod branch;
mod functions;
mod heredoc;
#[cfg(test)]
mod parity_tests;
mod scoped;
pub use scoped::scoped_commands;
mod skips;
mod statements;
mod test_cmd;
#[cfg(test)]
mod tests;
mod walk;
mod word;
use word::{plain_word, plain_word_text, substitution_body};

/// Parses a Bourne shell script with `tree-sitter-bash`, falling back to the
/// hand scanner when GitHub expressions are unclosed or the tree has errors.
pub(super) fn parse_ordered(script: &str, strict: bool, collect_skips: bool) -> Parse {
    parse_with(script, false, collect_skips, false)
        .unwrap_or_else(|| super::parse_ordered(script, strict, collect_skips))
}

pub(super) fn parse_step_bourne(script: &str, strict: bool, collect_skips: bool) -> Parse {
    parse_with(script, false, collect_skips, true).unwrap_or_else(|| {
        super::scan::run(script, strict, collect_skips, false, super::Dialect::Bourne)
    })
}

pub(super) fn parse_variadics(script: &str) -> Parse {
    try_parse_variadics(script).unwrap_or_else(|| super::parse_variadics_step(script, false))
}

pub(super) fn try_parse_variadics(script: &str) -> Option<Parse> {
    parse_with(script, true, false, false)
}

fn parse_with(
    script: &str,
    quoted_variadics: bool,
    collect_skips: bool,
    expand_echo_backticks: bool,
) -> Option<Parse> {
    let tree = mask_github_expressions(script).and_then(|masked| parse_tree(&masked))?;
    let mut walker = Walker::new(script, quoted_variadics, expand_echo_backticks);
    if collect_skips {
        walker.collect_skip_lines(tree.root_node());
    }
    walker.walk(tree.root_node(), false, false);
    walker.finish()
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
    pub(super) quoted_variadics: bool,
    pub(super) expand_echo_backticks: bool,
    char_offsets: Option<Vec<usize>>,
    commands: Vec<Command>,
    substitutions: Vec<(usize, usize, String)>,
    process_substitutions: Vec<usize>,
    pub(super) skip_lines: Vec<usize>,
    pub(super) heredoc_ranges: Vec<Range<usize>>,
    heredoc_bodies: Vec<HeredocBody>,
    pub(super) arithmetic_ranges: Vec<Range<usize>>,
    unread_heredoc_substitution: Option<usize>,
    pub(super) unsupported: bool,
    scoped: bool,
    shell_end: Option<usize>,
    functions: Vec<functions::Function<'a>>,
}

impl<'a> Walker<'a> {
    fn new(script: &'a str, quoted_variadics: bool, expand_echo_backticks: bool) -> Self {
        let char_offsets =
            (!script.is_ascii()).then(|| script.char_indices().map(|(offset, _)| offset).collect());
        Self {
            script,
            quoted_variadics,
            expand_echo_backticks,
            char_offsets,
            commands: Vec::new(),
            substitutions: Vec::new(),
            process_substitutions: Vec::new(),
            skip_lines: Vec::new(),
            heredoc_ranges: Vec::new(),
            heredoc_bodies: Vec::new(),
            arithmetic_ranges: Vec::new(),
            unread_heredoc_substitution: None,
            unsupported: false,
            scoped: false,
            shell_end: None,
            functions: Vec::new(),
        }
    }

    fn finish(mut self) -> Option<Parse> {
        if self.unsupported {
            return None;
        }
        self.apply_functions();
        self.commands.sort_by_key(|command| command.anchor);
        self.heredoc_ranges.sort_by_key(|range| range.start);
        Some(Parse {
            commands: self.commands,
            unterminated_heredoc: false,
            unterminated_quote: false,
            unterminated_substitution: false,
            substitutions: self.substitutions,
            process_substitutions: self.process_substitutions,
            skip_lines: self.skip_lines,
            heredoc_ranges: self.heredoc_ranges,
            heredoc_bodies: self.heredoc_bodies,
            arithmetic_ranges: self.arithmetic_ranges,
            unread_heredoc_substitution: self.unread_heredoc_substitution,
        })
    }

    pub(super) fn char_offset(&self, byte: usize) -> usize {
        self.char_offsets
            .as_ref()
            .map_or(byte, |offsets| offsets.partition_point(|at| *at < byte))
    }

    pub(super) fn record_substitution(&mut self, node: Node<'_>, process: bool) {
        self.record_substitution_quoted(node, process, false);
    }

    pub(super) fn record_substitution_quoted(
        &mut self,
        node: Node<'_>,
        process: bool,
        dquote: bool,
    ) {
        let raw = &self.script[node.byte_range()];
        let trimmed = raw.trim_start();
        if let Some(body) = word::substitution_body_quoted(trimmed, dquote) {
            let lead = raw.len() - trimmed.len();
            let line = node.start_position().row + 1 + raw[..lead].matches('\n').count();
            let offset = self.char_offset(node.start_byte() + lead);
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

    pub(super) fn record_arithmetic(&mut self, node: Node<'_>) {
        let range = self.char_offset(node.start_byte())..self.char_offset(node.end_byte());
        self.arithmetic_ranges.push(range);
    }

    pub(super) fn push_command(
        &mut self,
        node: Node<'_>,
        words: Vec<Word>,
        dynamic: bool,
        pipeline: bool,
        pipes_to_next: bool,
    ) {
        let mut command = Command {
            anchor: self.char_offset(node.start_byte()),
            shell_end: self.shell_end,
            conditional_end: branch::end(node).map(|byte| self.char_offset(byte)),
            dynamic,
            pipeline,
            pipes_to_next,
            words,
            ..Command::default()
        };
        command.inspect_redirect(walk::redirects_output(node, self.script));
        self.commands.push(command);
    }
}
