use super::exprs::{call_callee, split_navigation};
use super::types::clean_ident;
use crate::EmbeddedSqlSyntaxNames;
use tree_sitter::Node;

/// Collect call-target and type names from the whole syntax tree in one pass,
/// independent of receiver proof. `type_identifier` only appears in type positions,
/// so every occurrence is type evidence; every call callee is a call target.
pub(super) fn collect_syntax_names(root: Node<'_>, source: &str) -> EmbeddedSqlSyntaxNames {
    let mut names = EmbeddedSqlSyntaxNames::default();
    walk(root, source, &mut names);
    names
}

fn walk(node: Node<'_>, source: &str, names: &mut EmbeddedSqlSyntaxNames) {
    match node.kind() {
        "type_identifier" => {
            if let Some(raw) = source.get(node.byte_range()) {
                let name = clean_ident(raw);
                if !name.is_empty() {
                    names.type_names.insert(name.to_owned());
                }
            }
        }
        "call_expression" => {
            if let Some(callee) = call_callee(node) {
                if let Some(name) = callee_name(callee, source) {
                    names.call_targets.insert(name);
                }
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, names);
    }
}

fn callee_name(callee: Node<'_>, source: &str) -> Option<String> {
    match callee.kind() {
        "simple_identifier" | "identifier" => Some(
            clean_ident(source.get(callee.byte_range())?)
                .trim()
                .to_owned(),
        ),
        "navigation_expression" => {
            let (_, member) = split_navigation(callee, source)?;
            let name = member.trim();
            (!name.is_empty()).then(|| name.to_owned())
        }
        _ => None,
    }
}
