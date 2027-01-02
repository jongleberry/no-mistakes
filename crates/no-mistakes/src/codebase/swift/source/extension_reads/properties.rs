use super::super::extract_ast::{member_visibility, visit_property};
use crate::codebase::swift::exports::SwiftVis;
use crate::codebase::swift::types::SwiftPropertyOwner;
use crate::codebase::swift::SwiftFileFacts;
use tree_sitter::Node;

pub(super) fn collect_properties(
    body: Node<'_>,
    owner: &str,
    owner_vis: SwiftVis,
    is_ext: bool,
    source: &str,
    file: &mut SwiftFileFacts,
) {
    let mut pending = vec![(body, owner.to_string(), owner_vis, is_ext)];
    while let Some((body, owner, owner_vis, ext)) = pending.pop() {
        let default_vis = if ext { owner_vis } else { SwiftVis::Internal };
        for child in body.named_children(&mut body.walk()) {
            match child.kind() {
                "property_declaration" | "protocol_property_declaration" => {
                    let vis = if child.kind() == "protocol_property_declaration" {
                        Some(owner_vis)
                    } else {
                        member_visibility(child, source, default_vis)
                    };
                    let Some(vis) = vis else { continue };
                    let effective_vis = min_vis(owner_vis, vis);
                    let is_static = has_static_modifier(child, source);
                    let mut items = Vec::new();
                    visit_property(child, source, &mut items);
                    file.property_owners
                        .extend(items.into_iter().map(|(name, _, _)| SwiftPropertyOwner {
                            owner: owner.clone(),
                            name,
                            vis: effective_vis,
                            is_static,
                        }));
                }
                "class_declaration" | "protocol_declaration" => {
                    let Some(nested_vis) = member_visibility(child, source, default_vis) else {
                        continue;
                    };
                    if let (Some(name), Some(nested)) = (
                        child.child_by_field_name("name"),
                        child.child_by_field_name("body"),
                    ) {
                        pending.push((
                            nested,
                            format!("{owner}.{}", source[name.byte_range()].trim_matches('`')),
                            min_vis(owner_vis, nested_vis),
                            is_extension(child),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) fn is_extension(node: Node<'_>) -> bool {
    node.child_by_field_name("declaration_kind")
        .is_some_and(|kind| kind.kind() == "extension")
}

pub(super) fn has_static_modifier(node: Node<'_>, source: &str) -> bool {
    node.named_children(&mut node.walk()).any(|child| {
        child.kind() == "modifiers"
            && child
                .named_children(&mut child.walk())
                .any(|m| matches!(&source[m.byte_range()], "static" | "class"))
    })
}

fn min_vis(a: SwiftVis, b: SwiftVis) -> SwiftVis {
    match (a, b) {
        (SwiftVis::Internal, _) | (_, SwiftVis::Internal) => SwiftVis::Internal,
        (SwiftVis::Package, _) | (_, SwiftVis::Package) => SwiftVis::Package,
        (SwiftVis::Public, SwiftVis::Public) => SwiftVis::Public,
    }
}
