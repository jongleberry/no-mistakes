use super::super::SwiftFileFacts;
use super::annotated;
use crate::codebase::swift::SwiftTestMethod;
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
            record_testing(file, node, source);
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
            file.filter_blocker
                .get_or_insert(super::inherited::INHERITED);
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
            if node.kind() == "function_declaration" {
                record_xctest_method(file, short, node, source);
            }
        } else {
            file.filter_blocker = Some("Unresolved XCTest owner");
        }
    }
}

fn record_xctest_method(file: &mut SwiftFileFacts, owner: &str, node: Node<'_>, source: &str) {
    let Some(name_node) = node.child_by_field_name("name") else {
        file.filter_blocker = Some("Unsupported XCTest method identifier");
        return;
    };
    let name = source[name_node.byte_range()].trim_matches('`');
    if !name.starts_with("test") {
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if matches!(child.kind(), "parameter" | "class" | "static") {
            return;
        }
        if child.kind() == "modifiers" {
            let mut mc = child.walk();
            if child.named_children(&mut mc).any(|m| {
                m.kind() == "property_modifier"
                    && matches!(&source[m.byte_range()], "static" | "class")
            }) {
                return;
            }
        }
    }
    if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        file.filter_blocker = Some("Unsupported XCTest method identifier");
        return;
    }
    file.test_methods.insert(SwiftTestMethod {
        owner: owner.to_owned(),
        name: name.to_owned(),
        params: None,
        is_swift_testing: false,
    });
}

fn record_testing(file: &mut SwiftFileFacts, node: Node<'_>, source: &str) {
    // The outer suite prefix selects nested suites and all parameter cases.
    let mut outer = node;
    let mut depth = 0usize;
    while !outer
        .parent()
        .is_some_and(|parent| parent.kind() == "source_file")
    {
        let Some(owner) = outer
            .parent()
            .and_then(|body| body.parent())
            .filter(|owner| owner.kind() == "class_declaration")
        else {
            file.filter_blocker = Some("Unresolved Swift Testing owner");
            return;
        };
        outer = owner;
        depth += 1;
    }
    let Some(outer_name) = outer
        .child_by_field_name("name")
        .map(|name| source[name.byte_range()].trim_matches('`'))
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
    else {
        file.filter_blocker = Some("Unresolved Swift Testing identifier");
        return;
    };
    if depth >= 2 || (node.kind() == "class_declaration" && depth >= 1) {
        file.has_nested_test_suites = true;
    }
    // A top-level function ID continues with its argument labels, not a slash.
    let suffix = if outer.kind() == "function_declaration" {
        "("
    } else {
        ""
    };
    file.test_classes.insert(format!("{outer_name}{suffix}"));
    if node.kind() == "function_declaration" && depth <= 1 {
        let Some(fn_name) = node
            .child_by_field_name("name")
            .map(|n| source[n.byte_range()].trim_matches('`'))
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_'))
        else {
            file.filter_blocker = Some("Unsupported Swift Testing function identifier");
            return;
        };
        let owner = if depth == 0 {
            String::new()
        } else {
            outer_name.to_owned()
        };
        file.test_methods.insert(SwiftTestMethod {
            owner,
            name: fn_name.to_owned(),
            params: swift_testing_param_labels(node, source),
            is_swift_testing: true,
        });
    }
}

fn swift_testing_param_labels(node: Node<'_>, source: &str) -> Option<String> {
    let mut labels = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() != "parameter" {
            continue;
        }
        let external = child
            .child_by_field_name("external_name")
            .map(|n| source[n.byte_range()].trim().trim_matches('`'));
        let internal = child
            .child_by_field_name("name")
            .map(|n| source[n.byte_range()].trim().trim_matches('`'));
        labels.push(external.or(internal).unwrap_or("_"));
    }
    (!labels.is_empty()).then(|| format!("{}:", labels.join(":")))
}
