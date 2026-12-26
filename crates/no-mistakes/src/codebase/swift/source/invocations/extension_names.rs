use super::parse_helpers::{clean_ident, record_typealias};
use super::types::SwiftFileInvocations;
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::Node;

// Swift permits an extension to precede its file-scope typealias. Normalize
// the owner before assigning overload names, caller scopes or property keys.
pub(super) fn extension_names(
    root: Node<'_>,
    source: &str,
    module: Option<&str>,
    out: &mut SwiftFileInvocations,
) -> FxHashMap<usize, String> {
    let mut extensions = Vec::new();
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        if node.kind() == "typealias_declaration" {
            record_typealias(node, source, 0, &mut out.typealiases);
        } else if node
            .child_by_field_name("declaration_kind")
            .is_some_and(|k| k.kind() == "extension")
        {
            extensions.push(node);
        }
    }
    let mut names = fx_map();
    if extensions.is_empty() {
        return names;
    }
    let mut aliases = fx_map();
    for alias in &out.typealiases {
        if !alias.closure {
            aliases
                .entry(alias.alias.as_str())
                .and_modify(|v| *v = None)
                .or_insert(Some(alias.target.as_str()));
        }
    }
    for node in extensions {
        let Some(name) = node.child_by_field_name("name") else {
            continue;
        };
        let raw = clean_ident(&source[name.byte_range()]);
        let mut current = raw.as_str();
        for _ in 0..=aliases.len() {
            // The current module is already part of the declaration key.
            // Keep other qualifiers intact to avoid matching unrelated types.
            if let Some((head, ty)) = current.split_once('.') {
                if Some(head) == module {
                    current = ty;
                }
            }
            match aliases.get(current) {
                Some(Some(target)) => current = target,
                Some(None) => break,
                None => {
                    if current != raw {
                        names.insert(node.id(), current.to_owned());
                    }
                    break;
                }
            }
        }
    }
    names
}
