use super::types::{clean_ident, Binding, Scope, UsingScope};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) fn retain_unchanged(outer: &mut Scope, inner: &Scope) {
    outer.retain(|name, proof| {
        let Some(other) = inner.get(name) else {
            return false;
        };
        if other == proof {
            return true;
        }
        // A property write changes the stamp, but the command may still be proven.
        if let (Binding::Command(before), Binding::Command(after)) =
            (&mut proof.binding, &other.binding)
        {
            if before.creation == after.creation
                && before.has_connection == after.has_connection
                && before.transaction_valid == after.transaction_valid
            {
                if before.sql != after.sql {
                    before.sql = vec![None];
                }
                return true;
            }
        }
        false
    });
}

pub(super) fn remove_lambda_params(node: Node<'_>, source: &str, scope: &mut Scope) {
    if node.kind() == "identifier" {
        let name = clean_ident(source.get(node.byte_range()).unwrap_or_default());
        scope.remove(name);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "parameter" {
            if let Some(name) = child.child_by_field_name("name") {
                scope.remove(clean_ident(
                    source.get(name.byte_range()).unwrap_or_default(),
                ));
            }
        } else {
            remove_lambda_params(child, source, scope);
        }
    }
}

pub(super) fn collect_file_shadows(node: Node<'_>, source: &str, usings: &mut UsingScope) {
    if matches!(
        node.kind(),
        "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "enum_declaration"
    ) {
        if let Some(name) = node.child_by_field_name("name") {
            usings.record_shadowed_type(source.get(name.byte_range()).unwrap_or_default());
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_file_shadows(child, source, usings);
    }
}

pub(super) fn invalidate_mutations(node: Node<'_>, source: &str, scope: &mut Scope) {
    let mut removed = BTreeSet::new();
    let mut changed = BTreeSet::new();
    collect_mutations(node, source, &mut removed, &mut changed);
    let creations: BTreeSet<_> = changed
        .iter()
        .filter_map(|name| match scope.get(name) {
            Some(entry) => match &entry.binding {
                Binding::Command(command) => Some(command.creation),
                _ => None,
            },
            None => None,
        })
        .collect();
    scope.retain(|name, entry| {
        if let Binding::Command(command) = &mut entry.binding {
            if creations.contains(&command.creation) {
                command.sql = vec![None];
            }
        }
        !removed.contains(name)
    });
}

pub(super) fn collect_mutations(
    node: Node<'_>,
    source: &str,
    out: &mut BTreeSet<String>,
    changed: &mut BTreeSet<String>,
) {
    if let Some((name, command_text)) = mutation_target(node, source) {
        let names = if command_text {
            &mut *changed
        } else {
            &mut *out
        };
        names.insert(name.to_owned());
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_mutations(child, source, out, changed);
    }
}

pub(super) fn by_reference(node: Node<'_>) -> bool {
    node.kind() == "argument"
        && node
            .children(&mut node.walk())
            .any(|n| matches!(n.kind(), "ref" | "out"))
}

fn mutation_target<'a>(node: Node<'_>, source: &'a str) -> Option<(&'a str, bool)> {
    if by_reference(node) {
        let arg = node.named_children(&mut node.walk()).last()?;
        if arg.kind() == "identifier" {
            return Some((clean_ident(source.get(arg.byte_range())?), true));
        }
    }
    if node.kind() != "assignment_expression" {
        return None;
    }
    let left = node.child_by_field_name("left")?;
    let (receiver, command_text) = match left.kind() {
        "identifier" => (left, false),
        "member_access_expression" => {
            let member = left.child_by_field_name("name")?;
            let name = clean_ident(source.get(member.byte_range())?);
            if !matches!(name, "CommandText" | "Connection" | "Transaction") {
                return None;
            }
            (
                left.child_by_field_name("expression")?,
                name == "CommandText",
            )
        }
        _ => return None,
    };
    if receiver.kind() != "identifier" {
        return None;
    }
    Some((
        clean_ident(source.get(receiver.byte_range())?),
        command_text,
    ))
}
