use tree_sitter::Node;

pub(super) fn case_pattern(script: &str, node: Node<'_>) -> Option<(usize, usize)> {
    if node.kind() != "case_item" || node.has_error() {
        return None;
    }
    let mut cursor = node.walk();
    let close = node.children(&mut cursor).find(|child| child.kind() == ")")?;
    let start = node.start_byte();
    let end = close.end_byte();
    let mask_start = if script[start..end].contains(['$', '`']) {
        end - 1
    } else {
        start
    };
    Some((mask_start, end))
}

pub(super) fn guarded_directory(script: &str, mut node: Node<'_>) -> Option<usize> {
    let name = node.child_by_field_name("name")?;
    let start = name.start_byte();
    match &script[name.byte_range()] {
        "pushd" => node.parent().is_some_and(|parent| parent.kind() == "list").then_some(start),
        "cd" => {
            while let Some(parent) = node.parent().filter(|parent| parent.kind() == "list") {
                if parent.child(1).is_some_and(|op| op.kind() == "||" && node.end_byte() <= op.start_byte())
                    && parent.child(2).is_some_and(|fallback| !exits_shell(script, fallback))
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
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    if &script[name.byte_range()] != "exit" {
        return false;
    }
    let mut cursor = node.walk();
    let mut args = node.children_by_field_name("argument", &mut cursor);
    args.next().is_none_or(|arg| script[arg.byte_range()].parse::<i64>().is_ok()) && args.next().is_none()
}
