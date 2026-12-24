use super::super::scanner::{find_matching_delimiter, string_arg, Scanner};
use super::super::SwiftTargetFacts;
use super::arguments::{has_path, literal_name, literal_path, source_paths};
use super::parser::{manifest_dependencies, target_calls, Dependencies, TargetCall};
use super::references::is_dependency;
use super::written::{labeled_values, read_items};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree};

/// `tree` is the syntax tree of `source`.
pub(crate) fn parse_manifest_targets(tree: &Tree, source: &str) -> Vec<SwiftTargetFacts> {
    declarations(tree, source)
        .into_iter()
        .map(|(name, call)| {
            let deps = target_dependencies(tree, source, call.body);
            let (roots, guessed_root) = match call.default_source_root {
                None => (Vec::new(), false),
                Some(default_root) => {
                    let path = literal_path(call.body);
                    let guessed = path.is_none() && has_path(call.body);
                    let root = path.map(std::path::PathBuf::from).unwrap_or_else(|| {
                        no_mistakes_invocation::RepoPath::resolve_os_path(
                            std::path::Path::new(default_root),
                            &name,
                        )
                    });
                    (vec![root], guessed)
                }
            };
            SwiftTargetFacts {
                name,
                is_test: call.is_test,
                dependencies: deps.names,
                local_dependencies: deps.local,
                product_packages: deps.products,
                guessed_root,
                roots,
                sources: source_paths(call.body, "sources"),
                exclude: source_paths(call.body, "exclude").unwrap_or_default(),
                root_excludes: Default::default(),
                members: Vec::new(),
            }
        })
        .collect()
}

/// Target calls with a literal name. A dependency has the same form, as in
/// `let core: Target.Dependency = .target(name: "Core")`: it is left out when
/// the target is declared too.
fn declarations<'s>(tree: &Tree, source: &'s str) -> Vec<(String, TargetCall<'s>)> {
    let named = |call: TargetCall<'s>| Some((literal_name(call.body)?, call));
    let mut calls: Vec<_> = target_calls(source).into_iter().filter_map(named).collect();
    let mut counts = BTreeMap::<_, usize>::new();
    for (name, _) in &calls {
        *counts.entry(name.clone()).or_default() += 1;
    }
    let is_reference = |name: &String, call: &TargetCall<'_>| {
        counts[name] > 1 && !call.is_test && is_dependency(tree.root_node(), source, call.start)
    };
    let references: BTreeSet<_> = calls
        .iter()
        .filter(|(name, call)| is_reference(name, call))
        .map(|(_, call)| call.start)
        .collect();
    let declared: BTreeSet<_> = calls
        .iter()
        .filter(|(_, call)| !references.contains(&call.start))
        .map(|(name, _)| name.clone())
        .collect();
    calls.retain(|(name, call)| !references.contains(&call.start) || !declared.contains(name));
    calls
}

/// The value of `dependencies` in these arguments of a target.
pub(super) fn dependency_list<'t>(
    tree: &'t Tree,
    source: &str,
    arguments: &str,
) -> Option<Node<'t>> {
    let open = arguments.as_ptr() as usize - source.as_ptr() as usize - 1;
    let parenthesis = tree.root_node().descendant_for_byte_range(open, open + 1)?;
    let mut values = labeled_values(parenthesis.parent()?, source).into_iter();
    values.find_map(|(label, value)| (label == "dependencies").then_some(value))
}

/// The dependencies of the target with these arguments.
fn target_dependencies(tree: &Tree, source: &str, arguments: &str) -> Dependencies {
    let mut dependencies = Dependencies::default();
    if let Some(list) = dependency_list(tree, source, arguments) {
        read_items(list, &mut |item| {
            manifest_dependencies(&source[item.byte_range()], &mut dependencies);
            true
        });
    }
    dependencies
}

pub(crate) fn parse_local_package_paths(source: &str) -> Vec<String> {
    parse_local_package_bindings(source).into_keys().collect()
}

pub(crate) fn parse_local_package_bindings(
    source: &str,
) -> std::collections::BTreeMap<String, String> {
    let mut paths = std::collections::BTreeMap::new();
    let mut scanner = Scanner::new(source);
    while let Some(index) = scanner.next_code_index() {
        if !source[index..].starts_with(".package(") {
            continue;
        }
        let open = index + ".package".len();
        if let Some(close) = find_matching_delimiter(source, open, '(', ')') {
            let body = &source[open + 1..close];
            if let Some(path) = string_arg(body, "path") {
                let identity = string_arg(body, "name")
                    .unwrap_or_else(|| {
                        path.trim_end_matches('/')
                            .rsplit('/')
                            .next()
                            .unwrap_or(&path)
                            .to_string()
                    })
                    .to_ascii_lowercase();
                paths.insert(path, identity);
            }
            scanner.skip_to(close + 1);
        }
    }
    paths
}
