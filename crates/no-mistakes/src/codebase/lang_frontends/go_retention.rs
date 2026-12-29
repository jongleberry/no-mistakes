//! Index the standard sort contract only where a package calls sort.Sort.
//! Reuse the same normalized signatures as the Go interface graph.
use super::super::facts::LangFactMap;
use super::{children, text, Method, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

pub(super) fn sort_calls(root: Node<'_>, source: &str) -> Vec<Option<String>> {
    let mut imports = children(root);
    let mut names = BTreeSet::new();
    while let Some(node) = imports.pop() {
        match node.kind() {
            "import_declaration" | "import_spec_list" => imports.extend(children(node)),
            "import_spec"
                if field(node, "path", source)
                    .is_some_and(|s| s.trim_matches(['"', '`']) == "sort") =>
            {
                names.insert(field(node, "name", source).unwrap_or("sort"));
            }
            _ => {}
        }
    }
    let mut calls = Vec::new();
    if names.is_empty() {
        return calls;
    }
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        pending.extend(children(node));
        if node.kind() != "call_expression" {
            continue;
        }
        let Some(func) = node.child_by_field_name("function") else {
            continue;
        };
        if field(func, "field", source) != Some("Sort")
            || !field(func, "operand", source).is_some_and(|v| names.contains(v))
        {
            continue;
        }
        if let Some(arg) = node
            .child_by_field_name("arguments")
            .and_then(|args| args.named_child(0))
        {
            calls.push(argument_owner(arg, source).map(str::to_owned));
        }
    }
    calls
}

fn field<'a>(node: Node<'_>, key: &str, source: &'a str) -> Option<&'a str> {
    node.child_by_field_name(key).map(|n| text(n, source))
}

fn argument_owner<'a>(arg: Node<'_>, source: &'a str) -> Option<&'a str> {
    if arg.kind() == "composite_literal" {
        return field(arg, "type", source);
    }
    if arg.kind() != "identifier" {
        return None;
    }
    let mut node = arg.parent()?;
    while !matches!(node.kind(), "function_declaration" | "method_declaration") {
        if matches!(
            node.kind(),
            "func_literal" | "if_statement" | "for_statement"
        ) {
            return None;
        }
        if node.kind() == "block"
            && children(node)
                .iter()
                .any(|child| child.end_byte() < arg.start_byte())
        {
            return None;
        }
        node = node.parent()?;
    }
    for key in ["receiver", "parameters"] {
        let Some(list) = node.child_by_field_name(key) else {
            continue;
        };
        for param in children(list) {
            if param
                .children_by_field_name("name", &mut param.walk())
                .any(|n| text(n, source) == text(arg, source))
            {
                return field(param, "type", source).map(|s| s.trim_start_matches('*'));
            }
        }
    }
    None
}

fn sort_member(m: &Method) -> bool {
    match m.name.as_str() {
        "Len" => m.parameters.is_empty() && m.results == ["int"],
        "Swap" => m.parameters == ["int", "int"] && m.results.is_empty(),
        "Less" => m.parameters == ["int", "int"] && m.results == ["bool"],
        _ => false,
    }
}

#[derive(Default)]
pub(crate) struct Contracts<'a> {
    pub retained: BTreeSet<&'a str>,
    pub possible: BTreeSet<&'a str>,
}

pub(crate) fn contracts<'a>(facts: &'a LangFactMap, path: &Path) -> Contracts<'a> {
    let mut result = Contracts::default();
    let Some(target) = facts
        .files
        .get(path)
        .and_then(|file| file.go_types.as_deref())
    else {
        return result;
    };
    if target.methods.is_empty() {
        return result;
    }
    let package: Vec<&Types> = facts
        .files
        .iter()
        .filter(|(p, _)| {
            p.parent() == path.parent()
                && !p
                    .file_name()
                    .is_some_and(|name| name.as_encoded_bytes().ends_with(b"_test.go"))
        })
        .filter_map(|(_, f)| f.go_types.as_deref())
        .filter(|t| t.package == target.package)
        .collect();
    let mut sets = BTreeMap::<_, BTreeSet<_>>::new();
    for (owner, sig) in package.iter().flat_map(|t| &t.methods) {
        sets.entry(owner).or_default().insert(sig);
    }
    for (owner, sig) in &target.methods {
        let Some(set) = sets.get(owner) else { continue };
        let name = sig.name.as_str();
        if package
            .iter()
            .flat_map(|t| &t.interfaces)
            .any(|(_, required)| required.contains(sig) && required.iter().all(|m| set.contains(m)))
        {
            result.retained.insert(name);
        }
        if sort_member(sig) && set.iter().filter(|m| sort_member(m)).count() == 3 {
            for call in package.iter().flat_map(|t| &t.sort_calls) {
                match call {
                    Some(ty) if ty == owner => {
                        result.retained.insert(name);
                    }
                    None => {
                        result.possible.insert(name);
                    }
                    _ => {}
                }
            }
        }
    }
    result
}
