//! Text fed to a shell on standard input: here-documents, here-strings and
//! `echo` or `printf` output.

use super::nested::{command_option, is_shell, shell_script, ssh_command};
use super::{read, word, Place, Script, Word};
use crate::gh_api_shell::redirect_words::command_words;
use tree_sitter::Node;

pub(super) fn read_redirect(
    source: &str,
    redirect: Node<'_>,
    place: Place,
    script: &mut Script,
) -> Option<()> {
    let Some(statement) = redirect.parent() else {
        return Some(());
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
    if !owners.into_iter().any(|owner| feeds_shell(source, owner)) {
        return Some(());
    }
    let mut children = redirect
        .named_children(&mut redirect.walk())
        .collect::<Vec<_>>();
    if redirect.kind() == "herestring_redirect" {
        let Some(text) = children.pop() else {
            return Some(());
        };
        let text = word::decode(source, text, place.base);
        return run(&text.text, text.offset, place, script);
    }
    let quoted = children.iter().any(|child| {
        child.kind() == "heredoc_start" && source[child.byte_range()].contains(['\'', '"', '\\'])
    });
    let Some(body) = children.iter().find(|child| child.kind() == "heredoc_body") else {
        return Some(());
    };
    let base = place.base + body.start_byte();
    if quoted {
        return run(&source[body.byte_range()], base, place, script);
    }
    let mut text = Word {
        text: String::new(),
        literal: true,
        offset: base,
    };
    word::expanded(source, *body, body.byte_range(), &mut text);
    run(&text.text, base, place, script)
}

pub(super) fn read_pipeline(
    source: &str,
    pipeline: Node<'_>,
    place: Place,
    script: &mut Script,
) -> Option<()> {
    let stages: Vec<_> = pipeline.named_children(&mut pipeline.walk()).collect();
    for (index, stage) in stages.iter().enumerate() {
        if stage.kind() != "command" {
            continue;
        }
        if !stages[index + 1..]
            .iter()
            .any(|later| feeds_shell(source, *later))
        {
            continue;
        }
        let words = words(source, *stage);
        let prints = words
            .first()
            .is_some_and(|word| matches!(word.base_name(), "echo" | "printf"));
        for word in words.iter().skip(1).filter(|_| prints) {
            run(&word.text.replace("\\n", "\n"), word.offset, place, script)?;
        }
    }
    Some(())
}

fn run(source: &str, base: usize, place: Place, script: &mut Script) -> Option<()> {
    let inner = Place {
        base,
        parent: place.parent,
        depth: place.depth + 1,
    };
    read(source, inner, script)
}

fn words(source: &str, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child, 0))
        .collect()
}

/// Whether a command under `node` reads its standard input as a script.
fn feeds_shell(source: &str, node: Node<'_>) -> bool {
    if node.kind() == "heredoc_body" {
        return false;
    }
    if node.kind() == "command" {
        let words = words(source, node);
        return words.iter().enumerate().any(|(index, word)| {
            let rest = &words[index + 1..];
            match word.base_name() {
                name if is_shell(name) => shell_script(rest).is_none(),
                "su" | "runuser" => command_option(rest).is_none(),
                "ssh" => {
                    let remote = ssh_command(rest);
                    remote.is_empty()
                        || remote
                            .iter()
                            .any(|word| word.text.split_whitespace().next().is_some_and(is_shell))
                }
                "stdin" => word.text == "/dev/stdin",
                _ => false,
            }
        });
    }
    let found = node
        .named_children(&mut node.walk())
        .any(|child| feeds_shell(source, child));
    found
}
