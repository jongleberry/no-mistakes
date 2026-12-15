use super::{super::SwiftFileFacts, annotated};
use tree_sitter::Node;

pub(super) fn record(file: &mut SwiftFileFacts, node: Node<'_>, source: &str, runnable: bool) {
    if matches!(
        node.kind(),
        "inheritance_specifier" | "typealias_declaration"
    ) {
        crate::codebase::lang_frontends::native_bases::collect(
            node,
            source,
            &mut file.possible_bases,
        );
    }
    if !matches!(node.kind(), "class_declaration" | "function_declaration") {
        return;
    }
    // Swift Testing and XCTest can coexist, even on the same method.
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if annotated(child, source, "Test")
            || annotated(child, source, "Suite")
            || (child.kind() == "modifiers"
                && child.named_children(&mut child.walk()).any(|item| {
                    annotated(item, source, "Test") || annotated(item, source, "Suite")
                }))
        {
            file.filter_blocker = Some("Swift Testing declarations require the whole target");
            return;
        }
    }
    let owner = if node.kind() == "function_declaration" {
        if !runnable
            && !node
                .child_by_field_name("name")
                .is_some_and(|n| source[n.byte_range()].trim_matches('`').starts_with("test"))
        {
            return;
        }
        let Some(owner) = node.parent().and_then(|body| body.parent()) else {
            return;
        };
        owner
    } else if runnable {
        node
    } else {
        if node
            .child_by_field_name("declaration_kind")
            .is_some_and(|kind| kind.kind() == "class")
            && node
                .named_children(&mut cursor)
                .any(|child| child.kind() == "inheritance_specifier")
        {
            file.filter_blocker = Some("Class may inherit XCTest cases");
        }
        return;
    };
    if !owner.parent().is_some_and(|p| p.kind() == "source_file") {
        file.filter_blocker = Some("Nested or conditional XCTest owner");
        return;
    }
    if let Some(name) = owner.child_by_field_name("name") {
        let raw = &source[name.byte_range()];
        let short = raw
            .strip_prefix(&format!("{}.", file.target.as_deref().unwrap_or_default()))
            .unwrap_or(raw)
            .trim_matches('`');
        if short.chars().all(|c| c.is_alphanumeric() || c == '_') {
            file.test_classes.insert(short.to_owned());
        } else {
            file.filter_blocker = Some("Unresolved XCTest owner");
        }
    }
}
