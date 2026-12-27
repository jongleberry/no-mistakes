use super::trees::{children, field};
use super::{native, AllowKind, Cases};
use tree_sitter::Node;
pub(super) fn junit(node: Node<'_>, source: &str, imports: &[&str], cases: &mut Cases) {
    let Some(modifiers) = children(node).find(|n| n.kind() == "modifiers") else {
        return;
    };
    let mut test = false;
    let mut params = false;
    let mut disabled = Vec::new();
    for attr in
        children(modifiers).filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
    {
        let raw = source[attr.byte_range()]
            .trim_start_matches('@')
            .split('(')
            .next()
            .unwrap_or("")
            .trim();
        let raw = imports
            .iter()
            .find_map(|item| {
                let mut words = item.split_whitespace();
                let qualified = words.next()?;
                (words.next()? == "as" && words.next()? == raw).then_some(qualified)
            })
            .unwrap_or(raw);
        let name = raw.rsplit('.').next().unwrap_or("");
        let recognized = [
            "org.junit",
            "org.junit.jupiter.api",
            "org.junit.jupiter.params",
            "kotlin.test",
        ]
        .iter()
        .any(|package| {
            let full = format!("{package}.{name}");
            raw == full
                || (raw == name
                    && imports
                        .iter()
                        .any(|i| *i == full || *i == format!("{package}.*")))
        });
        if !recognized {
            continue;
        }
        match name {
            "Test" => test = true,
            "ParameterizedTest" | "RepeatedTest" => params = true,
            "Disabled" | "Ignore" => disabled.push((attr, name)),
            _ => {}
        }
    }
    if !test && !params && node.kind() != "class_declaration" {
        return;
    }
    for (attr, name) in disabled {
        let kind = if name == "Ignore" {
            AllowKind::Ignore
        } else {
            AllowKind::Disabled
        };
        cases.skip(attr.start_position().row + 1, kind, name);
    }
    if test && !params {
        let body = node.child_by_field_name("body").or_else(|| {
            children(node)
                .find(|n| n.kind() == "function_body")
                .and_then(|n| n.named_child(0))
        });
        if let Some(body) = body {
            cases.bodies.extend(native::block_body(
                body,
                source,
                node.start_position().row + 1,
                field(node, "name", source).to_owned(),
                node.parent().map(|n| n.start_byte() as u32),
            ));
        }
    }
}
