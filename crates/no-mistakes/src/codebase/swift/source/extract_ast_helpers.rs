// Extensions can precede their type. A private alias only restricts the
// spelling, and an inactive conditional declaration cannot prove visibility.
pub(super) fn unconditional_private_types(root: Node<'_>, source: &str) -> FxHashSet<String> {
    let mut hidden = crate::fx::fx_set();
    let mut depth = 0usize;
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        match node.kind() {
            "directive" => match node.child(0).map(|token| token.kind()) {
                Some("#if") => depth += 1,
                Some("#endif") => depth = depth.saturating_sub(1),
                _ => {}
            },
            "class_declaration" | "protocol_declaration"
                if depth == 0 && !is_extension(node) && !is_visible(node, source, true) =>
            {
                if let Some((name, _)) = type_decl_name(node, source) {
                    hidden.insert(name);
                }
            }
            _ => {}
        }
    }
    hidden
}

pub(super) fn member_visibility(
    node: Node<'_>,
    source: &str,
    default_vis: crate::codebase::swift::exports::SwiftVis,
) -> Option<crate::codebase::swift::exports::SwiftVis> {
    use crate::codebase::swift::exports::SwiftVis;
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
                return None;
            }
            if raw.starts_with("public") || raw.starts_with("open") {
                return Some(SwiftVis::Public);
            }
            if raw.starts_with("package") {
                return Some(SwiftVis::Package);
            }
            return Some(SwiftVis::Internal);
        }
    }
    Some(default_vis)
}

fn is_visible(node: Node<'_>, source: &str, default_visible: bool) -> bool {
    use crate::codebase::swift::exports::SwiftVis;
    let default = if default_visible {
        SwiftVis::Internal
    } else {
        return member_visibility(node, source, SwiftVis::Internal)
            .is_some_and(|vis| vis != SwiftVis::Internal || has_explicit_internal(node, source));
    };
    member_visibility(node, source, default).is_some()
}

fn has_explicit_internal(node: Node<'_>, source: &str) -> bool {
    node.named_children(&mut node.walk()).any(|child| {
        child.kind() == "modifiers"
            && child.named_children(&mut child.walk()).any(|modifier| {
                modifier.kind() == "visibility_modifier"
                    && source[modifier.byte_range()].trim() == "internal"
            })
    })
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
    raw != "_"
        && chars
            .next()
            .is_some_and(|first| first.is_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_alphanumeric() || ch == '_')
}
