//! Class files can supply inherited tests or helpers without being executable
//! targets. Keep them in the source inventory and in the support set.
use super::{DiscoveredTests, DiscoveryRequest, TestRunner};
use crate::codebase::lang_frontends::source_text::read_frontend_source;
use crate::codebase::ts_source::SourceStore;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

mod parse;
mod php;
mod suite;
#[cfg(test)]
mod tests;
use suite::{abstract_role, Role};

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
    let (support, both): (BTreeSet<_>, BTreeSet<_>) = discovered
        .tests
        .par_iter()
        .with_max_len(1)
        .filter_map(|path| match role(path, sources, runner, &custom) {
            Role::Test => None,
            Role::Support => Some(rayon::iter::Either::Left(path.clone())),
            Role::Both => Some(rayon::iter::Either::Right(path.clone())),
        })
        .partition_map(|item| item);
    discovered.support.extend(both);
    discovered.tests.retain(|path| !support.contains(path));
    discovered
        .targets_by_path
        .retain(|path, _| !support.contains(path));
    discovered.support.extend(support);
}

fn role(path: &Path, sources: &SourceStore, runner: TestRunner, custom: &[PathBuf]) -> Role {
    let Ok(source) = read_frontend_source(path, sources) else {
        return Role::Test;
    };
    let custom_php = custom.iter().any(|dir| path.starts_with(dir));
    if !needs_support_tree(&source, custom_php) {
        return Role::Test;
    }
    let Some(tree) = parse::parse_and_cache_facts(path, &source, sources, runner) else {
        return Role::Test;
    };
    let root = tree.root_node();
    if root.has_error() {
        return Role::Test;
    }
    if runner == TestRunner::Php {
        return if php::only_support(root, &source, custom_php) {
            Role::Support
        } else {
            Role::Test
        };
    }
    jvm_role(root, &source, runner == TestRunner::Kotlin)
}

// Only abstract classes can be support files in custom PHPUnit suites.
// PHP keywords ignore ASCII case. Leave positive matches to the parser.
fn needs_support_tree(source: &str, custom_php: bool) -> bool {
    let keyword = b"abstract";
    let mut candidates = source.as_bytes().windows(keyword.len());
    !custom_php || candidates.any(|word| word.eq_ignore_ascii_case(keyword))
}

fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|n| !n.is_extra())
        .collect::<Vec<_>>()
        .into_iter()
}

fn jvm_role(root: Node<'_>, source: &str, kotlin: bool) -> Role {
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
        return Role::Test;
    };
    if class.kind() != "class_declaration" || classes.next().is_some() {
        return Role::Test;
    }
    // A nested test or a suite runner can supply its own discovery semantics.
    // Kotlin permits an abstract class with no body.
    let body = children(class).find(|n| n.kind() == "class_body");
    if body.into_iter().flat_map(children).any(|n| match n.kind() {
        // A Kotlin companion supplies static utilities, and enum and
        // annotation declarations cannot be concrete JUnit subclasses.
        "class_declaration" if kotlin && non_test_type(n, source) => false,
        // Non-static Java inner classes need a concrete enclosing instance.
        "class_declaration" if !kotlin && !has_modifier(n, source, "static") => false,
        "class_declaration" => !empty_nested_type(n),
        "object_declaration" | "interface_declaration" => true,
        _ => false,
    }) {
        return Role::Test;
    }
    let modifiers = children(class).find(|n| n.kind() == "modifiers");
    if let Some(modifiers) = modifiers {
        if has_modifier(class, source, "abstract") {
            return abstract_role(modifiers, source, kotlin);
        }
        if children(modifiers).any(|n| n.kind().contains("annotation")) {
            return Role::Test;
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
        return Role::Test;
    }
    let mut methods = false;
    for member in body.into_iter().flat_map(children) {
        if !matches!(member.kind(), "method_declaration" | "function_declaration") {
            return Role::Test;
        }
        let Some(name) = member.child_by_field_name("name") else {
            return Role::Test;
        };
        let label = &source[name.byte_range()];
        if label.starts_with("test")
            || label == "suite"
            || children(member).any(|n| {
                n.kind() == "modifiers" && children(n).any(|m| m.kind().contains("annotation"))
            })
        {
            return Role::Test;
        }
        methods = true;
    }
    if methods {
        Role::Support
    } else {
        Role::Test
    }
}

fn has_modifier(class: Node<'_>, source: &str, keyword: &str) -> bool {
    children(class)
        .filter(|n| n.kind() == "modifiers")
        .any(|modifiers| {
            modifiers
                .children(&mut modifiers.walk())
                .any(|part| &source[part.byte_range()] == keyword)
        })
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

fn non_test_type(class: Node<'_>, source: &str) -> bool {
    children(class)
        .filter(|n| n.kind() == "modifiers")
        .any(|modifiers| {
            children(modifiers)
                .any(|part| matches!(&source[part.byte_range()], "enum" | "annotation"))
        })
}
