use super::exprs::{call_callee, split_navigation, unwrap_expr};
use super::scope::{extract_assignable_ident, loop_names};
use super::types::{Binding, Scope};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) fn invalidate(node: Node<'_>, source: &str, scope: &mut Scope, captured: bool) {
    let mut mutated = BTreeSet::new();
    collect_mutations(node, source, scope, &mut mutated);
    for name in mutated {
        if !captured || is_sql(scope, &name) {
            scope.remove(&name);
        }
    }
}

fn is_sql(scope: &Scope, name: &str) -> bool {
    scope
        .get(name)
        .is_some_and(|e| !e.immutable && matches!(e.binding, Binding::Sql(_)))
}

// A custom mutating extension is possible. Preserve known read-only String operations.
fn read_only(method: &str) -> bool {
    matches!(
        method,
        "uppercased"
            | "lowercased"
            | "capitalized"
            | "contains"
            | "hasPrefix"
            | "hasSuffix"
            | "starts"
            | "ends"
            | "prefix"
            | "suffix"
            | "dropFirst"
            | "dropLast"
            | "split"
            | "components"
            | "firstIndex"
            | "lastIndex"
            | "index"
            | "distance"
            | "range"
            | "ranges"
            | "replacingOccurrences"
            | "replacingCharacters"
            | "replacing"
            | "trimmingCharacters"
            | "appending"
            | "padding"
            | "filter"
            | "map"
            | "compactMap"
            | "flatMap"
            | "reduce"
            | "sorted"
            | "reversed"
            | "enumerated"
            | "count"
            | "allSatisfy"
            | "first"
            | "last"
            | "compare"
            | "caseInsensitiveCompare"
            | "data"
            | "utf8CString"
    )
}

pub(super) fn changed_sql<'a>(node: Node<'a>, source: &'a str, scope: &Scope) -> Option<&'a str> {
    let receiver = match node.kind() {
        "call_expression" => {
            let (target, method) = split_navigation(call_callee(node)?, source)?;
            if read_only(method) {
                return None;
            }
            target
        }
        "prefix_expression" if node.child(0)?.kind() == "&" => {
            node.child_by_field_name("target")?
        }
        _ => return None,
    };
    let name = extract_assignable_ident(unwrap_expr(receiver), source)?;
    is_sql(scope, name).then_some(name)
}

fn collect_mutations(node: Node<'_>, source: &str, scope: &Scope, out: &mut BTreeSet<String>) {
    if node.kind() == "for_statement" {
        let mut local = BTreeSet::new();
        for child in node.named_children(&mut node.walk()) {
            if Some(child) == node.child_by_field_name("collection") {
                collect_mutations(child, source, scope, out);
            } else {
                collect_mutations(child, source, scope, &mut local);
            }
        }
        let hidden = loop_names(node, source);
        out.extend(local.difference(&hidden).cloned());
        return;
    }
    if let Some(name) = changed_sql(node, source, scope) {
        out.insert(name.to_owned());
    }
    if node.kind() == "assignment" {
        if let Some(target) = node
            .child_by_field_name("target")
            .or_else(|| node.named_child(0))
        {
            if let Some(name) = extract_assignable_ident(target, source) {
                out.insert(name.to_owned());
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_mutations(child, source, scope, out);
    }
}
