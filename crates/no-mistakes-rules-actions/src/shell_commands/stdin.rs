//! Text fed to a shell on standard input: here-documents, here-strings and
//! `echo` or `printf` output.

use super::consumer::consumer_key;
use super::{read, word, Place, Script, Text, Unread, Word};
use crate::gh_api_shell::redirect_words::command_words;
use rustc_hash::FxHashMap;
use tree_sitter::Node;

mod pipeline;
use pipeline::transparent;

pub(super) struct Input {
    source: Text,
    place: Place,
    consumer: usize,
}

/// Read queued input after its consumer commands exist, so the input becomes
/// a child of the shell that consumes it instead of text in the calling shell.
pub(super) fn drain(script: &mut Script) {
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
            let place = Place {
                parent: Some(parent),
                ..input.place
            };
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

pub(super) fn read_redirect(source: &Text, redirect: Node<'_>, place: Place, script: &mut Script) {
    let Some(statement) = redirect.parent() else {
        return;
    };
    // `cat <<EOF | bash` puts the pipe inside the redirect.
    let mut owners = vec![redirect];
    match statement.child_by_field_name("body") {
        Some(body) if body.kind() == "list" => {
            owners.extend(body.named_child(body.named_child_count().saturating_sub(1) as u32));
        }
        Some(body) => owners.push(body),
        None => owners.push(statement),
    }
    let Some(consumer) = owners
        .into_iter()
        .find_map(|owner| consumer_key(source, owner, 0))
    else {
        return;
    };
    let mut children = redirect
        .named_children(&mut redirect.walk())
        .collect::<Vec<_>>();
    if redirect.kind() == "herestring_redirect" {
        if let Some(text) = children.pop() {
            queue(word::decode(source, text).value, place, consumer, script);
        }
        return;
    }
    let quoted = children.iter().any(|child| {
        child.kind() == "heredoc_start"
            && source.text[child.byte_range()].contains(['\'', '"', '\\'])
    });
    let Some(body) = children.iter().find(|child| child.kind() == "heredoc_body") else {
        return;
    };
    if quoted {
        return queue(source.slice(body.byte_range()), place, consumer, script);
    }
    let start = source.offset(body.start_byte());
    let end = if body.end_byte() == body.start_byte() {
        start
    } else {
        source.offset(body.end_byte() - 1) + 1
    };
    let mut text = Word {
        value: Text::default(),
        literal: true,
        splits: false,
        offset: start,
        span: start..end,
    };
    word::expanded(source, *body, body.byte_range(), &mut text);
    queue(text.value, place, consumer, script);
}

pub(super) fn read_pipeline(source: &Text, pipeline: Node<'_>, place: Place, script: &mut Script) {
    let stages: Vec<_> = pipeline.named_children(&mut pipeline.walk()).collect();
    for (index, stage) in stages.iter().enumerate() {
        if stage.kind() != "command" {
            continue;
        }
        let words = words(source, *stage);
        let prints = words
            .first()
            .is_some_and(|word| matches!(word.base_name(), "echo" | "printf"));
        if !prints {
            continue;
        }
        let mut consumer_at = index + 1;
        while stages
            .get(consumer_at)
            .is_some_and(|stage| transparent(source, *stage))
        {
            consumer_at += 1;
        }
        let direct = stages
            .get(consumer_at)
            .and_then(|stage| consumer_key(source, *stage, 0));
        let later = || {
            stages[index + 1..]
                .iter()
                .find_map(|later| consumer_key(source, *later, 0))
        };
        for word in words.iter().skip(1) {
            let value = line_breaks(&word.value);
            if let Some(consumer) = direct {
                queue(value, place, consumer, script);
            } else if later().is_some() {
                script.unread.push(Unread {
                    value,
                    parent: place.parent,
                });
            }
        }
    }
}

/// `printf` turns a written `\n` into a line break.
fn line_breaks(source: &Text) -> Text {
    let mut out = Text::default();
    let mut start = 0;
    for (at, _) in source.text.match_indices("\\n") {
        out.push_from(source, start..at);
        out.push('\n', source.offset(at));
        start = at + 2;
    }
    out.push_from(source, start..source.text.len());
    out
}

fn queue(source: Text, place: Place, consumer: usize, script: &mut Script) {
    let place = Place {
        depth: place.depth + 1,
        ..place
    };
    script.stdin_inputs.push(Input {
        source,
        place,
        consumer,
    });
}

pub(super) fn words(source: &Text, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect()
}
