//! Swift declarations named `Error`, which hide the standard protocol where they are visible.
use std::ops::Range;
use tree_sitter::Node;

/// A declared `Error` and the bytes of the file in which the bare name means it.
pub(super) struct ErrorName {
    scope: Range<usize>,
    takes_every: bool,
}

/// The body of a type or extension, with the type's full name.
struct TypeBody {
    name: String,
    range: Range<usize>,
}

/// Collects every `Error` that the file declares. A member of a type is visible in all bodies
/// of that type, extensions included. Any other one is visible in the block that holds it.
pub(super) fn collect(root: Node<'_>, src: &[u8]) -> Vec<ErrorName> {
    let mut found = Vec::new();
    let mut members = Vec::new();
    let mut bodies: Vec<TypeBody> = Vec::new();
    let mut stack = vec![(root, None::<usize>)];
    while let Some((node, mut owner)) = stack.pop() {
        if let Some(name) = declared_name(node, src) {
            if name == "Error" && !is_extension(node, src) {
                let takes_every = node
                    .child_by_field_name("value")
                    .and_then(|value| value.utf8_text(src).ok())
                    .is_some_and(is_every_error);
                let holder = node.parent().unwrap_or(root);
                match owner {
                    Some(owner) if is_type_body(holder) => members.push((owner, takes_every)),
                    _ => found.push(ErrorName {
                        scope: holder.byte_range(),
                        takes_every,
                    }),
                }
            }
            if node.kind() == "class_declaration" {
                bodies.push(TypeBody {
                    name: match owner {
                        Some(owner) => format!("{}.{name}", bodies[owner].name),
                        None => name.to_owned(),
                    },
                    range: node.byte_range(),
                });
                owner = Some(bodies.len() - 1);
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor).map(|child| (child, owner)));
    }
    for (owner, takes_every) in members {
        let same_type = bodies.iter().filter(|b| b.name == bodies[owner].name);
        found.extend(same_type.map(|body| ErrorName {
            scope: body.range.clone(),
            takes_every,
        }));
    }
    found
}

/// Whether a type named in a `catch` at `offset` takes every error. The nearest `Error` decides.
pub(super) fn takes_every_error(ty: &str, offset: usize, declared: &[ErrorName]) -> bool {
    if ty.strip_prefix("any ").unwrap_or(ty) != "Error" {
        return is_every_error(ty);
    }
    declared
        .iter()
        .filter(|error| error.scope.contains(&offset))
        .min_by_key(|error| error.scope.len())
        .is_none_or(|error| error.takes_every)
}

/// Names that no declaration in the file can hide.
fn is_every_error(ty: &str) -> bool {
    matches!(ty, "Swift.Error" | "any Swift.Error" | "NSError")
}

fn declared_name<'a>(node: Node<'_>, src: &'a [u8]) -> Option<&'a str> {
    let kind = node.kind();
    if !matches!(
        kind,
        "class_declaration" | "protocol_declaration" | "typealias_declaration"
    ) {
        return None;
    }
    node.child_by_field_name("name")?.utf8_text(src).ok()
}

/// `extension Error` adds to the standard protocol and declares nothing.
fn is_extension(node: Node<'_>, src: &[u8]) -> bool {
    node.child_by_field_name("declaration_kind")
        .and_then(|kind| kind.utf8_text(src).ok())
        == Some("extension")
}

fn is_type_body(node: Node<'_>) -> bool {
    matches!(node.kind(), "class_body" | "enum_class_body")
}
