//! Shell input queued until the command consuming it has been read.

use super::super::{read, Place, Script, Text, Unread};
use rustc_hash::FxHashMap;

pub(in crate::shell_commands) struct Input {
    source: Text,
    expanded_in_caller: bool,
    place: Place,
    consumer: usize,
}

/// Read queued input after its consumer commands exist, so the input becomes
/// a child of the shell that consumes it instead of text in the calling shell.
pub(in crate::shell_commands) fn drain(script: &mut Script) {
    let mut consumers = FxHashMap::default();
    index_consumers(&mut consumers, script, 0);
    loop {
        let inputs = std::mem::take(&mut script.stdin_inputs);
        if inputs.is_empty() {
            return;
        }
        for input in inputs {
            let parent = consumers.get(&input.consumer).copied();
            let Some(parent) = parent else {
                script.unread.push(Unread {
                    value: input.source,
                    parent: input.place.parent,
                });
                continue;
            };
            let parent_command = &script.commands[parent];
            let place = Place {
                parent: Some(parent),
                subshell: input.place.subshell || parent_command.in_subshell,
                subshell_scope: input.place.subshell_scope.or(parent_command.subshell_scope),
                ..input.place
            };
            if input.expanded_in_caller {
                script.unread_shell.push(Unread {
                    value: input.source.clone(),
                    parent: Some(parent),
                });
            }
            let before = script.commands.len();
            read(input.source, place, script);
            index_consumers(&mut consumers, script, before);
        }
    }
}

fn index_consumers(consumers: &mut FxHashMap<usize, usize>, script: &Script, start: usize) {
    for (index, command) in script.commands.iter().enumerate().skip(start) {
        if let Some(word) = command.words.first() {
            consumers.entry(word.offset).or_insert(index);
        }
    }
}

pub(in crate::shell_commands) fn queue(
    source: Text,
    expanded_in_caller: bool,
    place: Place,
    consumer: usize,
    script: &mut Script,
) {
    let place = Place {
        depth: place.depth + 1,
        ..place
    };
    script.stdin_inputs.push(Input {
        source,
        expanded_in_caller,
        place,
        consumer,
    });
}
