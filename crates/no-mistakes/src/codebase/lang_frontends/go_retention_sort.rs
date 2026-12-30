//! Parse Go sort.Sort calls and classify their argument owners.
use super::super::facts::{LangFactMap, LangFileFacts};
use super::{children, text, Method};
use std::collections::BTreeSet;
use std::path::Path;
use tree_sitter::Node;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum SortArg {
    Local(String),
    Qualified(String, String),
    Unresolved,
}

pub(super) fn sort_calls(root: Node<'_>, source: &str) -> Vec<SortArg> {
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
            calls.push(argument_owner(arg, source));
        }
    }
    calls
}

pub(super) fn field<'a>(node: Node<'_>, key: &str, source: &'a str) -> Option<&'a str> {
    node.child_by_field_name(key).map(|n| text(n, source))
}

fn type_ref(mut ty: Node<'_>, source: &str) -> SortArg {
    while ty.kind() == "pointer_type" {
        let Some(inner) = ty.named_child(0) else {
            return SortArg::Unresolved;
        };
        ty = inner;
    }
    if ty.kind() == "generic_type" {
        let Some(inner) = ty.child_by_field_name("type") else {
            return SortArg::Unresolved;
        };
        ty = inner;
    }
    match ty.kind() {
        "type_identifier" => SortArg::Local(text(ty, source).to_owned()),
        "qualified_type" => match (field(ty, "package", source), field(ty, "name", source)) {
            (Some(pkg), Some(name)) => SortArg::Qualified(pkg.to_owned(), name.to_owned()),
            _ => SortArg::Unresolved,
        },
        _ => SortArg::Unresolved,
    }
}

fn argument_owner(arg: Node<'_>, source: &str) -> SortArg {
    if arg.kind() == "composite_literal" {
        return arg
            .child_by_field_name("type")
            .map_or(SortArg::Unresolved, |ty| type_ref(ty, source));
    }
    if arg.kind() != "identifier" {
        return SortArg::Unresolved;
    }
    let Some(mut node) = arg.parent() else {
        return SortArg::Unresolved;
    };
    while !matches!(node.kind(), "function_declaration" | "method_declaration") {
        if matches!(
            node.kind(),
            "func_literal" | "if_statement" | "for_statement"
        ) || (node.kind() == "block"
            && children(node)
                .iter()
                .any(|child| child.end_byte() < arg.start_byte()))
        {
            return SortArg::Unresolved;
        }
        let Some(parent) = node.parent() else {
            return SortArg::Unresolved;
        };
        node = parent;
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
                return param
                    .child_by_field_name("type")
                    .map_or(SortArg::Unresolved, |ty| type_ref(ty, source));
            }
        }
    }
    SortArg::Unresolved
}

pub(super) fn sort_member(m: &Method) -> bool {
    match m.name.as_str() {
        "Len" => m.parameters.is_empty() && m.results == ["int"],
        "Swap" => m.parameters == ["int", "int"] && m.results.is_empty(),
        "Less" => m.parameters == ["int", "int"] && m.results == ["bool"],
        _ => false,
    }
}

pub(super) fn is_exported(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

pub(super) fn is_test_go(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().ends_with(b"_test.go"))
}

pub(super) fn match_import(
    facts: &LangFactMap,
    caller: &LangFileFacts,
    module: &str,
    pkg_name: &str,
    alias_needed: Option<&str>,
) -> Option<bool> {
    let names = caller.go_names.as_deref()?;
    let mut matched = false;
    let mut unique = true;
    for (import_path, aliases) in &names.go_import_aliases {
        let alias_ok = match alias_needed {
            Some(want) => {
                aliases.contains(&Some(want.to_owned()))
                    || (aliases.contains(&None) && pkg_name == want)
            }
            None => aliases.contains(&Some(".".to_owned())),
        };
        if !alias_ok {
            continue;
        }
        let mods = facts.go_modules(&caller.path, import_path);
        if mods.contains(&module) {
            matched = true;
            unique &= mods.len() == 1 && !facts.suffix_modules.contains(mods[0]);
        }
    }
    matched.then_some(unique)
}
