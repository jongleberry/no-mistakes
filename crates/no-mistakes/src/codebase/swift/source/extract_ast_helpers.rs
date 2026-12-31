fn is_visible(node: Node<'_>, source: &str, default_visible: bool) -> bool {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "modifiers" {
            continue;
        }
        let mut mc = child.walk();
        for modifier in child.named_children(&mut mc) {
            if modifier.kind() != "visibility_modifier" {
                continue;
            }
            // `private(set)` / `fileprivate(set)` only restrict the setter.
            let mut vc = modifier.walk();
            if modifier.children(&mut vc).any(|c| c.kind() == "set") {
                continue;
            }
            let raw = source[modifier.byte_range()].trim();
            if raw.starts_with("private") || raw.starts_with("fileprivate") {
                return false;
            }
            if raw.starts_with("public")
                || raw.starts_with("open")
                || raw.starts_with("package")
                || raw.starts_with("internal")
            {
                return true;
            }
        }
    }
    default_visible
}

fn type_decl_name(node: Node<'_>, source: &str) -> Option<(String, usize)> {
    let name_node = node.child_by_field_name("name")?;
    let mut stack = vec![name_node];
    while let Some(cur) = stack.pop() {
        if matches!(cur.kind(), "type_identifier" | "simple_identifier") {
            let raw = source[cur.byte_range()].trim().trim_matches('`');
            return is_swift_ident(raw).then(|| (raw.to_string(), cur.start_byte()));
        }
        let start = stack.len();
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
        stack[start..].reverse();
    }
    None
}

fn push_ident(
    node: Node<'_>,
    source: &str,
    kind: &'static str,
    items: &mut Vec<(String, usize, &'static str)>,
) {
    let raw = source[node.byte_range()].trim().trim_matches('`');
    if is_swift_ident(raw) {
        items.push((raw.to_string(), node.start_byte(), kind));
    }
}

fn is_swift_ident(raw: &str) -> bool {
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    raw != "_"
        && (first.is_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_alphanumeric() || ch == '_')
}
