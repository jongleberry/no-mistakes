use super::names::called;
use super::written::{call_arguments, is_literal, read_items};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree};

const PRODUCT_KINDS: [&str; 3] = ["library", "executable", "plugin"];

/// The products of a manifest with the targets of each.
#[derive(Default)]
pub(crate) struct ManifestProducts {
    pub(crate) targets: BTreeMap<String, Vec<String>>,
    /// Products of `targets` that can hold more targets than the ones read.
    pub(crate) partial: BTreeSet<String>,
}

/// `tree` is the syntax tree of `source`.
pub(crate) fn parse_manifest_products(tree: &Tree, source: &str) -> ManifestProducts {
    let mut products = ManifestProducts::default();
    // From the end of the manifest: the last product of a name counts.
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if let Some((name, targets, is_whole)) = read_product(node, source) {
            if !products.targets.contains_key(&name) {
                if !is_whole {
                    products.partial.insert(name.clone());
                }
                products.targets.insert(name, targets);
            }
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    products
}

impl ManifestProducts {
    /// A product without a readable target is usually named like its target.
    pub(crate) fn guess_targets(&mut self, is_target: impl Fn(&str) -> bool) {
        for name in self.partial.iter().filter(|name| is_target(name)) {
            if let Some(targets) = self.targets.get_mut(name).filter(|known| known.is_empty()) {
                targets.push(name.clone());
            }
        }
    }
}

/// Name and targets of a product, and whether these are all of its targets.
fn read_product(call: Node<'_>, source: &str) -> Option<(String, Vec<String>, bool)> {
    let is_kind = |name: &str| PRODUCT_KINDS.contains(&name);
    let arguments = call_arguments(called(call)?, call, source, is_kind)?;
    let value = |wanted| arguments.iter().find(|(label, _)| *label == wanted);
    let literal = |node: Node<'_>| {
        let text = &source[node.byte_range()];
        is_literal(node, source).then(|| text.trim_matches('"').to_string())
    };
    let name = literal(value("name")?.1)?;
    let mut targets = Vec::new();
    let is_whole = read_items(value("targets")?.1, &mut |item| {
        let target = literal(item);
        targets.extend(target.clone());
        target.is_some()
    });
    Some((name, targets, is_whole))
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
