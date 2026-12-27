use super::ast::{call_target_name, child_of_kind};
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::{Node, Tree};

// A remote call (including the call in &Shop.Price.of/1) has one alias
// receiver. Its individual segments do not refer to modules on their own.
fn is_module_use(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == "struct"
            || (parent.kind() == "dot"
                && parent.child_by_field_name("left") == Some(node)
                && parent.parent().is_some_and(|call| call.kind() == "call"))
    })
}

// A binding is visible after the directive until the containing block ends.
// Keep a stack per name so a nested alias does not leak into the next test.
type Prefixes<'a> = FxHashMap<&'a str, Vec<(usize, &'a str)>>;

fn bind_prefix<'a>(call: Node<'_>, source: &'a str, prefixes: &mut Prefixes<'a>) {
    let Some(args) = child_of_kind(call, "arguments") else {
        return;
    };
    let Some(module) = child_of_kind(args, "alias") else {
        return;
    };
    let path = &source[module.byte_range()];
    let renamed = child_of_kind(args, "keywords").and_then(|keywords| {
        let mut cursor = keywords.walk();
        let mut pairs = keywords.named_children(&mut cursor);
        pairs.find_map(|pair| {
            let key = pair.child_by_field_name("key")?;
            let value = pair.child_by_field_name("value")?;
            (source[key.byte_range()].trim() == "as:" && value.kind() == "alias")
                .then(|| &source[value.byte_range()])
        })
    });
    let short = renamed.unwrap_or_else(|| path.rsplit('.').next().unwrap_or(path));
    let end = call.parent().map_or(source.len(), |block| block.end_byte());
    prefixes.entry(short).or_default().push((end, path));
}

fn expand(name: &str, position: usize, prefixes: &mut Prefixes<'_>) -> String {
    let Some((head, tail)) = name.split_once('.') else {
        return name.into();
    };
    if let Some(bindings) = prefixes.get_mut(head) {
        while bindings.last().is_some_and(|(end, _)| *end <= position) {
            bindings.pop();
        }
        if let Some((_, path)) = bindings.last() {
            return format!("{path}.{tail}");
        }
    }
    name.split_whitespace().collect()
}

pub(super) fn module_references(
    source: &str,
    tree: Option<&Tree>,
    imports: &[String],
) -> Vec<String> {
    let mut names = imports.to_vec();
    let mut prefixes = fx_map();
    let mut pending: Vec<_> = tree.map(Tree::root_node).into_iter().collect();
    while let Some(node) = pending.pop() {
        match node.kind() {
            "call" if call_target_name(node, source) == Some("alias") => {
                bind_prefix(node, source, &mut prefixes);
                continue;
            }
            "alias" => {
                let name = &source[node.byte_range()];
                if !name.contains('.') || is_module_use(node) {
                    names.push(expand(name, node.start_byte(), &mut prefixes));
                }
            }
            _ => {}
        }
        let start = pending.len();
        pending.extend(node.named_children(&mut node.walk()));
        pending[start..].reverse();
    }
    names.sort();
    names.dedup();
    names
}
