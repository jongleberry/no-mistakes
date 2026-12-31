use super::super::types::{SwiftResource, SwiftResourcePath};
use super::super::SwiftTargetFacts;
use super::arguments::{has_value, literal_argument, literal_name, source_paths};
use super::dependencies::Dependencies;
use super::parser::{target_calls, TargetCall};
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
                    let path = literal_argument(call.body, "path");
                    let guessed = path.is_none() && has_value(call.body, "path");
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
                import_packages: deps.import_packages,
                guessed_root,
                roots,
                resources: target_resources(tree, source, call.body),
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
    target_argument(tree, source, arguments, "dependencies")
}

fn target_argument<'t>(
    tree: &'t Tree,
    source: &str,
    arguments: &str,
    name: &str,
) -> Option<Node<'t>> {
    let open = arguments.as_ptr() as usize - source.as_ptr() as usize - 1;
    let mut values = labeled_values(argument_list(tree, open)?, source).into_iter();
    values.find_map(|(label, value)| (label == name).then_some(value))
}

fn target_resources(tree: &Tree, source: &str, body: &str) -> Vec<SwiftResource> {
    let mut resources = Vec::new();
    if let Some(list) = target_argument(tree, source, body, "resources") {
        read_items(list, &mut |item| {
            if let Some(resource) = resource_declaration(item, source) {
                resources.push(resource);
            }
            true
        });
    }
    resources
}

fn resource_declaration(item: Node<'_>, source: &str) -> Option<SwiftResource> {
    let callee = super::names::called(item)?;
    let (_, kind) = source[callee.byte_range()].rsplit_once('.')?;
    if !matches!(kind, "copy" | "process" | "embedInCode") {
        return None;
    }
    let args = item.named_child(1)?.named_child(0)?;
    let (None, path) = super::written::argument_values(args, source)
        .into_iter()
        .next()?
    else {
        return None;
    };
    super::written::is_literal(path, source).then(|| SwiftResource {
        path: SwiftResourcePath::Declared(source[path.byte_range()].trim_matches('"').into()),
        copies_whole: kind == "copy",
    })
}

/// The arguments whose parenthesis opens at `open`.
pub(super) fn argument_list(tree: &Tree, open: usize) -> Option<Node<'_>> {
    let parenthesis = tree.root_node().descendant_for_byte_range(open, open + 1)?;
    parenthesis.parent()
}

/// The dependencies of the target with these arguments.
fn target_dependencies(tree: &Tree, source: &str, arguments: &str) -> Dependencies {
    let mut dependencies = Dependencies::default();
    if let Some(list) = dependency_list(tree, source, arguments) {
        read_items(list, &mut |item| {
            dependencies.read(item, source);
            true
        });
    }
    dependencies
}
