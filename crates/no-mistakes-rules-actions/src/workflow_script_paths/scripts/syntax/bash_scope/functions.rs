//! Track commands run in a function's own shell, including calls through other functions.
use super::super::super::cd::is_directory_command;
use super::{words, Node};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Calls {
    callers: BTreeMap<String, Vec<(String, usize)>>,
    direct: Vec<(String, usize)>,
}

impl Calls {
    pub(super) fn record(
        &mut self,
        script: &str,
        function: Node<'_>,
        parsed: &words::Parse,
        offset: impl Fn(usize) -> usize,
    ) {
        let Some(name) = function.child_by_field_name("name") else {
            return;
        };
        let caller = &script[name.byte_range()];
        let mut pending = vec![function];
        while let Some(node) = pending.pop() {
            match node.kind() {
                "subshell" | "command_substitution" | "process_substitution" => continue,
                "function_definition" if node != function => continue,
                "command" => {
                    let start = offset(node.start_byte());
                    let end = offset(node.end_byte());
                    let index = parsed.commands.partition_point(|c| c.anchor < start);
                    let Some(command) = parsed.commands.get(index).filter(|c| c.anchor < end)
                    else {
                        continue;
                    };
                    if let Some((callee, at)) = words::command_at(&command.words) {
                        let definition = (caller.to_owned(), offset(function.end_byte()));
                        if is_directory_command(&callee, &command.words[at + 1..], command.dynamic)
                        {
                            self.direct.push(definition);
                        } else {
                            self.callers.entry(callee).or_default().push(definition);
                        }
                    }
                }
                _ => pending.extend(node.named_children(&mut node.walk())),
            }
        }
    }

    pub(super) fn effects(
        mut self,
        inherited: &BTreeMap<String, usize>,
    ) -> BTreeMap<String, usize> {
        let mut effects = BTreeMap::new();
        self.direct
            .extend(inherited.iter().map(|(name, end)| (name.clone(), *end)));
        while let Some((name, end)) = self.direct.pop() {
            // Remove each callee once to bound propagation through recursive wrappers.
            if let Some(callers) = self.callers.remove(&name) {
                self.direct.extend(callers);
            }
            let first = effects.entry(name).or_insert(end);
            *first = (*first).min(end);
        }
        effects
    }
}
