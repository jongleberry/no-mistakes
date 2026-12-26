use super::super::pipeline::PipelineUncertainty;
use super::{options::pipeline_setting, words};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use std::collections::VecDeque;
use tree_sitter::{Node, Parser};

mod locations;
use locations::{guarded_directory, is_option_builtin, wrapper_prefix};

#[derive(Default)]
pub(in super::super) struct BashScope {
    pub(in super::super) subshells: Vec<(usize, usize)>,
    pub(in super::super) parsed: Option<words::Parse>,
    pub(in super::super) directory_functions: std::collections::BTreeMap<String, usize>,
    plain_offsets: Vec<usize>,
    guarded_directories: Vec<usize>,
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
        let masked = mask_github_expressions(script);
        let parse_input = masked.as_deref().unwrap_or(script);
        let Some(tree) = parser.parse(parse_input, None) else {
            return scope;
        };
        if masked.is_some() {
            scope.parsed = words::scoped_commands(script, tree.root_node());
        }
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
            if matches!(node.kind(), "command_substitution" | "process_substitution") {
                continue;
            }
            let isolated = match node.kind() {
                "subshell" => bash || scope.parsed.is_some(),
                "function_definition" => scope.parsed.is_some(),
                _ => false,
            };
            if isolated && !node.has_error() {
                scope
                    .subshells
                    .push((char_offset(node.start_byte()), char_offset(node.end_byte())));
            }
            if scope.parsed.is_some() && node.kind() == "command" {
                if let Some((name, end)) = directory_function(script, node) {
                    scope
                        .directory_functions
                        .entry(name.to_owned())
                        .or_insert(char_offset(end));
                }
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

// A brace body runs in the caller's shell. An intervening subshell
// confines the directory change even when the function is called.
fn directory_function<'a>(script: &'a str, mut node: Node<'_>) -> Option<(&'a str, usize)> {
    let name = node.child_by_field_name("name")?;
    if !matches!(&script[name.byte_range()], "cd" | "pushd" | "popd") {
        return None;
    }
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "subshell" => return None,
            "function_definition" => {
                let name = parent.child_by_field_name("name")?;
                return Some((&script[name.byte_range()], parent.end_byte()));
            }
            _ => node = parent,
        }
    }
    None
}
