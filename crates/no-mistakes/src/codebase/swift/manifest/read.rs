use super::super::scanner::{find_label_colon, find_matching_delimiter, string_arg, Scanner};
use super::super::source::parse_tree;
use super::super::SwiftTargetFacts;
use super::arguments::{has_path, literal_path, source_paths, target_name};
use super::parser::{dependencies_body, manifest_dependencies};

pub(crate) fn parse_manifest_targets(source: &str) -> Vec<SwiftTargetFacts> {
    super::parser::target_calls(source)
        .into_iter()
        .filter_map(|call| {
            let name = target_name(call.body)?;
            let deps = dependencies_body(call.body)
                .map(manifest_dependencies)
                .unwrap_or_default();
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
            Some(SwiftTargetFacts {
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
            })
        })
        .collect()
}

pub(crate) fn parse_manifest_products(
    source: &str,
) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut products = std::collections::BTreeMap::new();
    let mut scanner = Scanner::new(source);
    while let Some(index) = scanner.next_code_index() {
        let rest = &source[index..];
        let Some(call) = [".library(", ".executable(", ".plugin("]
            .into_iter()
            .find(|call| rest.starts_with(call))
        else {
            continue;
        };
        let open = index + call.len() - 1;
        let Some(close) = find_matching_delimiter(source, open, '(', ')') else {
            continue;
        };
        let body = &source[open + 1..close];
        if let (Some(name), Some(targets)) = (
            string_arg(body, "name"),
            labeled_array_body(body, "targets"),
        ) {
            products.insert(name, manifest_dependencies(targets).names);
        }
        scanner.skip_to(close + 1);
    }
    products
}

/// Whether the manifest can offer products beyond the `read` ones: an item or a
/// list that is not a literal, or a use of `products` outside `Package(...)`.
pub(crate) fn has_unread_products(source: &str, read: usize) -> bool {
    let tree = parse_tree(source);
    let text = |node: tree_sitter::Node<'_>| &source[node.byte_range()];
    let mut declared = 0;
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        let mut cursor = node.walk();
        let label = node.child_by_field_name("name").map(text);
        if node.kind() == "value_argument" && label == Some("products") {
            let list = node.child_by_field_name("value");
            let Some(list) = list.filter(|list| list.kind() == "array_literal") else {
                return true;
            };
            let items = list.named_children(&mut cursor);
            declared += items.filter(|item| !item.is_extra()).count();
        } else if node.kind() == "simple_identifier" && text(node) == "products" {
            return true;
        } else {
            pending.extend(node.named_children(&mut cursor));
        }
    }
    declared != read
}

fn labeled_array_body<'a>(body: &'a str, label: &str) -> Option<&'a str> {
    let colon = find_label_colon(body, label)?;
    let open = body[colon + 1..]
        .char_indices()
        .find_map(|(offset, ch)| (!ch.is_whitespace()).then_some((colon + 1 + offset, ch)))?;
    (open.1 == '[').then_some(())?;
    let close = find_matching_delimiter(body, open.0, '[', ']')?;
    body.get(open.0 + 1..close)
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
