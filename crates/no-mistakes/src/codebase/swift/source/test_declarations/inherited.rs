use super::super::SwiftFileFacts;
use crate::codebase::swift::types::XCTestClass;
use tree_sitter::Node;

pub(super) const INHERITED: &str = "Class may inherit XCTest cases";

/// Keep a local XCTest base distinct from a final class awaiting target resolution.
/// A second top-level declaration can supply shared behavior or another runner.
pub(super) fn record(root: Node<'_>, source: &str, file: &mut SwiftFileFacts) {
    if file.has_parse_error {
        return;
    }
    let mut class = None;
    let mut isolated = true;
    for node in root.named_children(&mut root.walk()) {
        match node.kind() {
            "import_declaration" => {}
            "class_declaration" if class.is_none() => class = Some(node),
            "directive" | "class_declaration" => return,
            _ if !node.is_extra() => isolated = false,
            _ => {}
        }
    }
    if let Some(node) = class {
        file.xctest_class = classify(node, source, file, isolated);
    }
}

fn classify(
    node: Node<'_>,
    source: &str,
    file: &SwiftFileFacts,
    isolated: bool,
) -> Option<XCTestClass> {
    if node.child_by_field_name("declaration_kind")?.kind() != "class" {
        return None;
    }
    let name = &source[node.child_by_field_name("name")?.byte_range()];
    let mut parent = None;
    let mut is_final = false;
    for child in node.named_children(&mut node.walk()) {
        match child.kind() {
            "modifiers" => {
                for item in child.named_children(&mut child.walk()) {
                    match &source[item.byte_range()] {
                        "final" => is_final = true,
                        "@MainActor" | "internal" => {}
                        _ => return None,
                    }
                }
            }
            "inheritance_specifier" if parent.is_none() => {
                parent = Some(&source[child.child_by_field_name("inherits_from")?.byte_range()]);
            }
            "inheritance_specifier" | "type_parameters" => return None,
            _ => {}
        }
    }
    let base = parent?;
    // Only the base names XCTest, so a subclass file compiles without the import.
    if !is_final
        && matches!(base, "XCTestCase" | "XCTest.XCTestCase")
        && file.imports.iter().any(|name| name == "XCTest")
    {
        return Some(XCTestClass::Base(name.to_owned()));
    }
    if isolated
        && is_final
        && file.filter_blocker == Some(INHERITED)
        && file.test_classes.len() == 1
        && file.test_classes.contains(name)
        && only_test_members(file, name)
        && file.possible_bases.len() == 1
        && file.possible_bases.contains(base)
    {
        return Some(XCTestClass::Final(base.to_owned()));
    }
    None
}

// A visible helper could affect a sibling even when the owner is final.
// The declaration collector already excludes local and private helpers.
fn only_test_members(file: &SwiftFileFacts, name: &str) -> bool {
    if file.test_methods.is_empty() {
        return false;
    }
    let methods: std::collections::HashSet<_> = file
        .test_methods
        .iter()
        .map(|method| method.name.as_str())
        .collect();
    file.declarations
        .iter()
        .all(|decl| decl == name || methods.contains(decl.as_str()))
}
