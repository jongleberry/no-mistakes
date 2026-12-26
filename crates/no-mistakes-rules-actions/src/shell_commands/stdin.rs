//! Text fed to a shell on standard input: here-documents, here-strings and
//! `echo` or `printf` output.

use super::consumer::feeds_shell;
use super::{read, word, Place, Script, Text, Word};
use crate::gh_api_shell::redirect_words::command_words;
use tree_sitter::Node;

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
    if !owners
        .into_iter()
        .any(|owner| feeds_shell(source, owner, 0))
    {
        return;
    }
    let mut children = redirect
        .named_children(&mut redirect.walk())
        .collect::<Vec<_>>();
    if redirect.kind() == "herestring_redirect" {
        if let Some(text) = children.pop() {
            run(word::decode(source, text).value, place, script);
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
        return run(source.slice(body.byte_range()), place, script);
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
    run(text.value, place, script);
}

pub(super) fn read_pipeline(source: &Text, pipeline: Node<'_>, place: Place, script: &mut Script) {
    let stages: Vec<_> = pipeline.named_children(&mut pipeline.walk()).collect();
    for (index, stage) in stages.iter().enumerate() {
        let fed = stages[index + 1..]
            .iter()
            .any(|later| feeds_shell(source, *later, 0));
        if stage.kind() != "command" || !fed {
            continue;
        }
        let words = words(source, *stage);
        let prints = words
            .first()
            .is_some_and(|word| matches!(word.base_name(), "echo" | "printf"));
        for word in words.iter().skip(1).filter(|_| prints) {
            run(line_breaks(&word.value), place, script);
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

fn run(source: Text, place: Place, script: &mut Script) {
    let inner = Place {
        parent: place.parent,
        depth: place.depth + 1,
    };
    read(source, inner, script);
}

pub(super) fn words(source: &Text, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect()
}
