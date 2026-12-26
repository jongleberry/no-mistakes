//! Text fed to a shell on standard input: here-documents, here-strings and
//! `echo` or `printf` output.

mod format;

use super::consumer::feeds_shell;
use super::{read, word, Place, Script, Text, Unread, Word};
use crate::gh_api_shell::redirect_words::command_words;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use tree_sitter::Node;

pub(super) enum Printer {
    Echo,
    Printf,
}

/// Unwrap leading shell wrappers and return the command head and its arguments.
pub(super) fn command_head(words: &[Word]) -> Option<(&Word, &[Word])> {
    let wrapped: Vec<_> = words
        .iter()
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: word.splits,
        })
        .collect();
    let WrapperOutcome::Command(command) = read_wrappers(&wrapped) else {
        return None;
    };
    let head = words.get(command.command_index)?;
    Some((head, &words[command.command_index + 1..]))
}

/// Unwrap leading shell wrappers and identify `echo` or `printf`.
pub(super) fn printed_command(words: &[Word]) -> Option<(Printer, &[Word])> {
    let (first, args) = command_head(words)?;
    let printer = match first.base_name() {
        "echo" => Printer::Echo,
        "printf" => Printer::Printf,
        _ => return None,
    };
    Some((printer, args))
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
    let mut text = Word {
        value: Text::default(),
        literal: true,
        splits: false,
        offset: source.offset(body.start_byte()),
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
        let Some((printer, args)) = printed_command(&words) else {
            continue;
        };
        let output = match printer {
            Printer::Echo => format::echo_stdout(args),
            Printer::Printf => format::printf_stdout(args),
        };
        match output {
            Some(format::Stdout::Parsed(text)) => run(text, place, script),
            Some(format::Stdout::Unread(text)) => script.unread.push(Unread {
                value: text,
                parent: place.parent,
            }),
            None => {}
        }
    }
}

fn run(source: Text, place: Place, script: &mut Script) {
    let inner = Place {
        depth: place.depth + 1,
        ..place
    };
    read(source, inner, script);
}

pub(super) fn words(source: &Text, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect()
}
