//! Class files can supply inherited tests or helpers without being executable
//! targets. Keep them in the source inventory and in the support set.
use super::{DiscoveredTests, DiscoveryRequest, TestRunner};
use crate::codebase::lang_frontends::source_text::read_frontend_source;
use crate::codebase::ts_source::SourceStore;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

mod php;

pub(super) fn split(request: DiscoveryRequest<'_>, discovered: &mut DiscoveredTests) {
    let Some(sources) = request.sources else {
        return;
    };
    let runner = request.runner;
    if !matches!(
        runner,
        TestRunner::Java | TestRunner::Kotlin | TestRunner::Php
    ) {
        return;
    }
    let custom = php::custom_roots(request, sources, &mut discovered.warnings);
    let support: BTreeSet<_> = discovered
        .tests
        .par_iter()
        .filter(|path| {
            !custom.iter().any(|dir| path.starts_with(dir)) && is_support(path, sources, runner)
        })
        .cloned()
        .collect();
    discovered.tests.retain(|path| !support.contains(path));
    discovered
        .targets_by_path
        .retain(|path, _| !support.contains(path));
    discovered.support.extend(support);
}

fn is_support(path: &Path, sources: &SourceStore, runner: TestRunner) -> bool {
    let Ok(source) = read_frontend_source(path, sources) else {
        return false;
    };
    let Some(tree) = sources.queue_tree(path, &source) else {
        return false;
    };
    let root = tree.root_node();
    if root.has_error() {
        return false;
    }
    if runner == TestRunner::Php {
        return php::only_support(root, &source);
    }
    jvm_support(root, &source)
}

fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|n| !n.is_extra())
        .collect::<Vec<_>>()
        .into_iter()
}

fn jvm_support(root: Node<'_>, source: &str) -> bool {
    let mut classes = children(root).filter(|n| {
        !matches!(
            n.kind(),
            "package_declaration"
                | "package_header"
                | "import_declaration"
                | "import"
                | "file_annotation"
        )
    });
    let Some(class) = classes.next() else {
        return false;
    };
    if class.kind() != "class_declaration" || classes.next().is_some() {
        return false;
    }
    // A nested test or a suite runner can supply its own discovery semantics.
    let Some(body) = children(class).find(|n| n.kind() == "class_body") else {
        return false;
    };
    if children(body).any(|n| match n.kind() {
        "class_declaration" => !empty_nested_type(n),
        "object_declaration" | "interface_declaration" | "companion_object" => true,
        _ => false,
    }) {
        return false;
    }
    let mut cursor = class.walk();
    let modifiers = children(class).find(|n| n.kind() == "modifiers");
    if let Some(modifiers) = modifiers {
        if children(modifiers).any(|n| n.kind().contains("annotation")) {
            return false;
        }
        if modifiers
            .children(&mut cursor)
            .any(|n| &source[n.byte_range()] == "abstract")
        {
            return true;
        }
    }
    // A concrete class can inherit its entire suite. Keep empty declarations
    // and unfamiliar syntax, and only drop plain, unannotated helper methods.
    if children(class).any(|n| {
        matches!(
            n.kind(),
            "superclass" | "super_interfaces" | "delegation_specifiers"
        )
    }) {
        return false;
    }
    let mut methods = false;
    for member in children(body) {
        if !matches!(member.kind(), "method_declaration" | "function_declaration") {
            return false;
        }
        let Some(name) = member.child_by_field_name("name") else {
            return false;
        };
        let label = &source[name.byte_range()];
        if label.starts_with("test")
            || label == "suite"
            || children(member).any(|n| {
                n.kind() == "modifiers" && children(n).any(|m| m.kind().contains("annotation"))
            })
        {
            return false;
        }
        methods = true;
    }
    methods
}

// Generic placeholder types with empty bodies cannot run tests. Preserve a
// second top-level class, or a nested type with members, annotations or bases.
fn empty_nested_type(node: Node<'_>) -> bool {
    !children(node).any(|part| match part.kind() {
        "superclass" | "super_interfaces" | "delegation_specifiers" => true,
        "modifiers" => children(part).any(|m| m.kind().contains("annotation")),
        "class_body" => children(part).next().is_some(),
        _ => false,
    })
}
