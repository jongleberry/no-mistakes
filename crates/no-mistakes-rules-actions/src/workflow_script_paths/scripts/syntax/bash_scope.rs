use super::super::pipeline::PipelineUncertainty;
use super::{options::pipeline_setting, words};
use std::collections::VecDeque;
use tree_sitter::{Node, Parser};

mod locations;
use locations::{
    case_pattern, case_substitutions, guarded_directory, is_option_builtin, wrapper_prefix,
};

#[derive(Default)]
pub(in super::super) struct BashScope {
    pub(in super::super) subshells: Vec<(usize, usize)>,
    plain_offsets: Vec<usize>,
    guarded_directories: Vec<usize>,
    pub(in super::super) case_patterns: Vec<(usize, usize)>,
    pub(in super::super) case_substitutions: Vec<(usize, usize)>,
    uncertain: VecDeque<(usize, PipelineUncertainty, bool)>,
}

impl BashScope {
    pub(in super::super) fn inspect(script: &str, line_offset: usize, bash: bool) -> Self {
        let mut scope = Self::default();
        let mut parser = Parser::new();
        if parser
            .set_language(&tree_sitter_bash::LANGUAGE.into())
            .is_err()
        {
            return scope;
        }
        let Some(tree) = parser.parse(script, None) else {
            return scope;
        };
        let offsets = (!script.is_ascii()).then(|| {
            script
                .char_indices()
                .map(|(offset, _)| offset)
                .collect::<Vec<_>>()
        });
        let char_offset = |byte| {
            offsets.as_ref().map_or(byte, |offsets| {
                offsets.partition_point(|offset| *offset < byte)
            })
        };
        let mut pending = vec![tree.root_node()];
        while let Some(node) = pending.pop() {
            if node.kind() == "command_substitution" {
                continue;
            }
            if bash
                && node.kind() == "subshell"
                && !node.has_error()
                && node.parent().is_some_and(|p| p.kind() == "pipeline")
            {
                scope
                    .subshells
                    .push((char_offset(node.start_byte()), char_offset(node.end_byte())));
            }
            if let Some((start, end)) = case_pattern(node) {
                scope
                    .case_patterns
                    .push((char_offset(start), char_offset(end)));
                case_substitutions(node, end, |start, end| {
                    scope
                        .case_substitutions
                        .push((char_offset(start), char_offset(end)));
                });
            }
            if bash && node.kind() == "command" {
                if let Some(byte) = guarded_directory(script, node) {
                    scope.guarded_directories.push(char_offset(byte));
                }
                match inspect_command(script, node, line_offset) {
                    Ok(Some(byte)) => scope.plain_offsets.push(char_offset(byte)),
                    Ok(None) => {}
                    Err(change) => scope.uncertain.push_back((
                        char_offset(node.start_byte()),
                        change,
                        affects_current_shell(node),
                    )),
                }
            }
            let mut cursor = node.walk();
            let start = pending.len();
            pending.extend(node.named_children(&mut cursor));
            pending[start..].reverse();
        }
        scope
    }

    pub(in super::super) fn is_plain(&self, start: usize, end: usize) -> bool {
        contains_offset(&self.plain_offsets, start, end)
    }

    pub(in super::super) fn guards_directory(&self, start: usize, end: usize) -> bool {
        contains_offset(&self.guarded_directories, start, end)
    }

    pub(in super::super) fn take_uncertainty_before(
        &mut self,
        end: usize,
    ) -> Option<(PipelineUncertainty, bool)> {
        self.uncertain
            .front()
            .filter(|(start, _, _)| *start < end)?;
        self.uncertain.pop_front().map(|(_, c, a)| (c, a))
    }
}

fn affects_current_shell(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        if matches!(parent.kind(), "subshell" | "function_definition") {
            return false;
        }
        node = parent;
    }
    true
}

fn contains_offset(offsets: &[usize], start: usize, end: usize) -> bool {
    let index = offsets.partition_point(|offset| *offset < start);
    offsets.get(index).is_some_and(|offset| *offset < end)
}

fn inspect_command(
    script: &str,
    node: Node<'_>,
    line_offset: usize,
) -> Result<Option<usize>, PipelineUncertainty> {
    let Some(raw_name) = node.child_by_field_name("name") else {
        return Ok(None);
    };
    let line = raw_name.start_position().row + 1 + line_offset;
    let start = raw_name.start_byte();
    let raw_name = &script[raw_name.byte_range()];
    let direct = is_option_builtin(raw_name);
    if !direct
        && !matches!(
            raw_name,
            "command" | "builtin" | "time" | "exec" | "env" | "nohup"
        )
    {
        return Ok(None);
    }
    let plain = direct
        && !node.has_error()
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == "program")
        && !node.next_sibling().is_some_and(|next| next.kind() == "&");
    if plain {
        return Ok(Some(start));
    }
    let parsed = words::parse_with_quoted_variadics(&script[node.byte_range()]);
    for command in parsed.commands {
        let skip = wrapper_prefix(raw_name, &command.words);
        if let Some((name, at)) = command.words.get(skip..).and_then(words::command_at) {
            pipeline_setting(&name, &command, at + skip, line, true)?;
        }
    }
    Ok(None)
}
