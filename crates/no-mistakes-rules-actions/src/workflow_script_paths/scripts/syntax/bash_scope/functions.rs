//! Track commands run in a function's own shell, including calls through other functions.
use super::{words, Node};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Calls(BTreeMap<String, Vec<(String, usize)>>);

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
                    if let Some((callee, _)) = words::command_at(&command.words) {
                        self.0
                            .entry(callee)
                            .or_default()
                            .push((caller.to_owned(), offset(function.end_byte())));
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
        let mut effects = inherited.clone();
        let mut pending = ["cd", "popd", "pushd"].map(String::from).to_vec();
        pending.extend(inherited.keys().cloned());
        while let Some(name) = pending.pop() {
            // Removing a visited callee bounds recursive and mutually recursive calls.
            for (caller, end) in self.0.remove(&name).unwrap_or_default() {
                pending.push(caller.clone());
                let first = effects.entry(caller).or_insert(end);
                *first = (*first).min(end);
            }
        }
        effects
    }
}
