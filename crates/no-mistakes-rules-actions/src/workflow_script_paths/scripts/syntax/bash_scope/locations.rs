use super::words;
use tree_sitter::Node;

pub(super) fn case_pattern(node: Node<'_>) -> Option<(usize, usize)> {
    if node.kind() != "case_item" || node.has_error() {
        return None;
    }
    let mut cursor = node.walk();
    let close = node
        .children(&mut cursor)
        .find(|child| child.kind() == ")")?;
    Some((node.start_byte(), close.end_byte()))
}

pub(super) fn case_substitutions(node: Node<'_>, end: usize, mut record: impl FnMut(usize, usize)) {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.kind() == "command_substitution" {
            record(node.start_byte(), node.end_byte());
            continue;
        }
        let mut cursor = node.walk();
        let start = pending.len();
        pending.extend(
            node.named_children(&mut cursor)
                .take_while(|child| child.end_byte() < end),
        );
        pending[start..].reverse();
    }
}

pub(super) fn guarded_directory(script: &str, mut node: Node<'_>) -> Option<usize> {
    let name = node.child_by_field_name("name")?;
    let start = name.start_byte();
    let directory_command = match &script[name.byte_range()] {
        "command" => node.child_by_field_name("argument")?,
        _ => name,
    };
    match &script[directory_command.byte_range()] {
        "pushd" => node
            .parent()
            .is_some_and(|parent| parent.kind() == "list")
            .then_some(start),
        "cd" => {
            while let Some(parent) = node.parent().filter(|parent| parent.kind() == "list") {
                if parent.child(1).is_some_and(|op| op.kind() == "||")
                    && parent.child(2).is_some_and(|fallback| {
                        node.start_byte() >= fallback.start_byte() || !exits_shell(script, fallback)
                    })
                {
                    return Some(start);
                }
                node = parent;
            }
            None
        }
        _ => None,
    }
}

fn exits_shell(script: &str, node: Node<'_>) -> bool {
    if node.kind() == "compound_statement" {
        let mut cursor = node.walk();
        let mut commands = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() != "comment")
            .peekable();
        while let Some(command) = commands.next() {
            if command
                .next_sibling()
                .is_some_and(|next| next.kind() == "&")
            {
                return false;
            }
            if commands.peek().is_none() {
                return exits_shell(script, command);
            }
            if !is_logging_command(script, command) {
                return false;
            }
        }
        return false;
    }
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    if &script[name.byte_range()] != "exit" {
        return false;
    }
    let mut cursor = node.walk();
    let mut args = node.children_by_field_name("argument", &mut cursor);
    args.next()
        .is_none_or(|arg| script[arg.byte_range()].parse::<i64>().is_ok())
        && args.next().is_none()
}

fn is_logging_command(script: &str, node: Node<'_>) -> bool {
    let command = node.child_by_field_name("body").unwrap_or(node);
    command.kind() == "command"
        && command
            .child_by_field_name("name")
            .is_some_and(|name| matches!(&script[name.byte_range()], "echo" | "printf" | ":"))
}

pub(super) fn is_option_builtin(raw_name: &str) -> bool {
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

pub(super) fn wrapper_prefix(name: &str, words: &[words::Word]) -> usize {
    if !matches!(name, "builtin" | "command") {
        return 0;
    }
    let Some(mut offset) = words.iter().position(|word| word.text == name) else {
        return 0;
    };
    while let Some(wrapper) = words
        .get(offset)
        .map(|word| word.text.as_str())
        .filter(|text| matches!(*text, "builtin" | "command"))
    {
        offset += 1;
        while let Some(word) = words.get(offset) {
            if word.text == "--" {
                offset += 1;
                break;
            }
            if wrapper == "command" && word.text == "-p" {
                offset += 1;
                continue;
            }
            if word.text.starts_with('-') {
                return offset;
            }
            break;
        }
    }
    offset
}
