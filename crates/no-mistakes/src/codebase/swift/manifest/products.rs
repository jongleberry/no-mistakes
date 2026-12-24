use super::super::scanner::{find_matching_delimiter, Scanner};
use super::arguments::{complete_argument, is_literal_list, literal_name};
use super::parser::{list_body, manifest_dependencies};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Tree;

/// The products of a manifest with the targets of each.
#[derive(Default)]
pub(crate) struct ManifestProducts {
    pub(crate) targets: BTreeMap<String, Vec<String>>,
    /// Products of `targets` that can hold more targets than the ones read.
    pub(crate) partial: BTreeSet<String>,
}

pub(crate) fn parse_manifest_products(source: &str) -> ManifestProducts {
    let mut products = ManifestProducts::default();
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
        scanner.skip_to(close + 1);
        let body = &source[open + 1..close];
        let (Some(name), Some((list, rest))) = (literal_name(body), list_body(body, "targets"))
        else {
            continue;
        };
        let targets = manifest_dependencies(list).names;
        if !is_literal_list(list) || !complete_argument(rest) {
            // Without any target the product is as good as not read.
            if targets.is_empty() {
                continue;
            }
            products.partial.insert(name.clone());
        }
        products.targets.insert(name, targets);
    }
    products
}

/// Whether the manifest can offer more than the products that were read
/// completely: an item or a list that is not a literal, or a use of `products`
/// outside `Package(...)`. `tree` is the syntax tree of `source`.
pub(crate) fn has_unread_products(tree: &Tree, source: &str, read: &ManifestProducts) -> bool {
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
    declared != read.targets.len() - read.partial.len()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
