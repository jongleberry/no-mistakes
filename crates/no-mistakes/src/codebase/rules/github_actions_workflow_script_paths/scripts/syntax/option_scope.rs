use super::{options::pipeline_setting, words, ScriptHit};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub(in super::super) struct OptionScope {
    plain_offsets: Vec<usize>,
    uncertain: Option<(usize, ScriptHit)>,
}

impl OptionScope {
    pub(in super::super) fn inspect(script: &str, line_offset: usize) -> Self {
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
            if node.kind() == "command" {
                match inspect_command(script, node, line_offset) {
                    Ok(Some(byte)) => scope.plain_offsets.push(char_offset(byte)),
                    Ok(None) => {}
                    Err(hit) => {
                        scope.uncertain = Some((char_offset(node.start_byte()), hit));
                        break;
                    }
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
        let index = self.plain_offsets.partition_point(|offset| *offset < start);
        self.plain_offsets
            .get(index)
            .is_some_and(|offset| *offset < end)
    }

    pub(in super::super) fn take_uncertainty_before(&mut self, end: usize) -> Option<ScriptHit> {
        self.uncertain
            .take_if(|(start, _)| *start < end)
            .map(|(_, hit)| hit)
    }
}

fn inspect_command(
    script: &str,
    node: Node<'_>,
    line_offset: usize,
) -> Result<Option<usize>, ScriptHit> {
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
    let parsed = words::parse(&script[node.byte_range()]);
    for command in parsed.commands {
        let skip = usize::from(raw_name == "builtin");
        if let Some((name, at)) = command.words.get(skip..).and_then(words::command_at) {
            pipeline_setting(&name, &command, at + skip, line, true)?;
        }
    }
    Ok(None)
}

fn is_option_builtin(raw_name: &str) -> bool {
    let names = ["shopt", "set"];
    names.contains(&raw_name)
        || (raw_name.contains(['\'', '"', '\\'])
            && words::parse(raw_name).commands.iter().any(|command| {
                !command.dynamic
                    && command
                        .words
                        .first()
                        .is_some_and(|word| names.contains(&word.text.as_str()))
            }))
}
