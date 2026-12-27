//! Go package declarations have a wider scope than file-local imports.
//! Keep each directory's parsed trees until its package bindings are known.
use super::{children, parse, scan_tree, text, Node};
use crate::query_reached_per_item::{resolve, Ctx};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[doc(hidden)]
pub fn project_go_directory(
    files: &[(String, Option<Arc<str>>, bool)],
    ctx: &Ctx<'_>,
) -> Vec<RuleFinding> {
    let language = tree_sitter_go::LANGUAGE.into();
    let mut packages = HashMap::<_, Names>::new();
    let mut parsed = Vec::new();
    let mut incomplete = false;
    let mut incomplete_tests = false;
    let mut findings = Vec::new();
    for (file, source, selected) in files {
        let Some((source, tree)) = source
            .as_deref()
            .and_then(|source| parse(source, &language).map(|tree| (source, tree)))
        else {
            // Without a readable package clause this file may shadow a
            // built-in in any package in this directory. Test code only
            // affects test files. Respect the report filter either way.
            if file.ends_with("_test.go") {
                incomplete_tests = true;
            } else {
                incomplete = true;
            }
            if *selected {
                findings.extend(resolve::unreadable(file, ctx));
            }
            continue;
        };
        let root = tree.root_node();
        let package = children(root)
            .find(|node| node.kind() == "package_clause")
            .and_then(|node| node.named_child(0))
            .map_or("", |name| text(name, source));
        let is_test = file.ends_with("_test.go");
        let names = packages.entry((package, is_test)).or_default();
        for node in children(root) {
            declarations(node, source, names);
        }
        if *selected {
            parsed.push((file, source, tree, package, is_test));
        }
    }
    for (file, source, tree, package, is_test) in parsed {
        let sources = [false, true].into_iter().filter(|&test| !test || is_test);
        let mut names = Names {
            incomplete: incomplete || (is_test && incomplete_tests),
            ..Names::default()
        };
        for package_names in sources.filter_map(|test| packages.get(&(package, test))) {
            names.functions.extend(&package_names.functions);
            names.other.extend(&package_names.other);
        }
        let scan = scan_tree(source, "go", &tree, names);
        findings.extend(resolve::project_scan(file, &scan, ctx));
    }
    findings
}

#[derive(Default)]
pub(super) struct Names<'a> {
    pub(super) functions: HashSet<&'a str>,
    pub(super) other: HashSet<&'a str>,
    pub(super) incomplete: bool,
}

fn declarations<'a>(node: Node<'_>, source: &'a str, names: &mut Names<'a>) {
    match node.kind() {
        "function_declaration" => {
            if let Some(name) = node.child_by_field_name("name") {
                names.functions.insert(text(name, source));
            }
        }
        "var_spec" | "const_spec" | "type_spec" | "type_alias" => {
            let mut cursor = node.walk();
            for name in node.children_by_field_name("name", &mut cursor) {
                names.other.insert(text(name, source));
            }
        }
        "var_declaration" | "const_declaration" | "type_declaration" | "var_spec_list" => {
            for child in children(node) {
                declarations(child, source, names);
            }
        }
        _ => {}
    }
}
