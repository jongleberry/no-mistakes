//! Here-document and here-string text queued for a shell consumer.

use super::super::consumer::consumer_key;
use super::super::{word, Place, Script, Text, Unread, Word};
use super::display::stdout_is_just_printed;
use super::input;
use std::ops::Range;
use tree_sitter::Node;

pub(in crate::shell_commands) fn read_redirect(
    source: &Text,
    root: Node<'_>,
    redirect: Node<'_>,
    place: Place,
    consumed: &mut Vec<Range<usize>>,
    script: &mut Script,
) {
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
    let Some(input_consumer) = owners
        .into_iter()
        .find_map(|owner| consumer_key(source, owner, 0))
    else {
        return;
    };
    let inner_place = Place {
        stdout_printed: stdout_is_just_printed(source, root, statement, place.stdout_printed),
        ..place
    };
    let mut children = redirect
        .named_children(&mut redirect.walk())
        .collect::<Vec<_>>();
    if redirect.kind() == "herestring_redirect" {
        if let Some(text) = children.pop() {
            let (decoded, unread) =
                word::decode_expanded(source, text, place.depth, place.ifs_modified, consumed);
            push_unread(unread, place.parent, script);
            input::queue(
                decoded.value,
                !decoded.literal,
                inner_place,
                input_consumer,
                script,
            );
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
        return input::queue(
            source.slice(body.byte_range()),
            false,
            inner_place,
            input_consumer,
            script,
        );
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
    let unread = word::expanded_with_depth(
        source,
        *body,
        body.byte_range(),
        place.depth,
        place.ifs_modified,
        consumed,
        &mut text,
    );
    push_unread(unread, place.parent, script);
    input::queue(
        text.value,
        !text.literal,
        inner_place,
        input_consumer,
        script,
    );
}

fn push_unread(unread: Vec<Text>, parent: Option<usize>, script: &mut Script) {
    for value in unread {
        script.unread.push(Unread { value, parent });
    }
}
