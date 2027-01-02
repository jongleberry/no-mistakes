use super::super::csharp_declarations::enclosing_type_name;
use super::super::csharp_type_shape::CSharpTypeShape;
use super::super::type_model::CSharpTypeDeclaration;
use super::typed_bindings::{ident, TypedBindings};
use std::rc::Rc;
use tree_sitter::Node;

pub(super) enum ReceiverShape {
    Direct(Rc<CSharpTypeShape>),
    Chain(Rc<CSharpTypeShape>, Vec<String>),
    Member {
        owner: usize,
        member: String,
        path: Vec<String>,
        type_fallback: bool,
    },
    Unknown,
}

pub(super) fn receiver_shape<'a>(
    expr: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
    types: &[CSharpTypeDeclaration],
) -> ReceiverShape {
    match expr.kind() {
        "this" | "this_expression" => enclosing_type_name(expr, source)
            .map(|name| ReceiverShape::Direct(Rc::new(CSharpTypeShape::simple(name))))
            .unwrap_or(ReceiverShape::Unknown),
        "identifier" => {
            let name = ident(expr, source);
            match bindings.resolve(name, expr.start_byte(), source) {
                Some(Some(ty)) => return ReceiverShape::Direct(ty),
                Some(None) => return ReceiverShape::Unknown,
                None => {}
            }
            if let Some(owner) = enclosing_type_owner(expr.start_byte(), types) {
                return ReceiverShape::Member {
                    owner,
                    member: name.to_string(),
                    path: Vec::new(),
                    type_fallback: name.starts_with(|ch: char| ch.is_ascii_uppercase()),
                };
            }
            if name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
                return ReceiverShape::Direct(Rc::new(CSharpTypeShape::simple(name)));
            }
            ReceiverShape::Unknown
        }
        "object_creation_expression" | "cast_expression" => expr
            .child_by_field_name("type")
            .and_then(|ty| bindings.type_shape(ty, source))
            .map(ReceiverShape::Direct)
            .unwrap_or(ReceiverShape::Unknown),
        "element_access_expression" => {
            let Some(base) = expr.named_child(0) else {
                return ReceiverShape::Unknown;
            };
            match receiver_shape(base, source, bindings, types) {
                ReceiverShape::Direct(shape) => shape
                    .collection_element()
                    .map(Rc::new)
                    .map(ReceiverShape::Direct)
                    .unwrap_or(ReceiverShape::Unknown),
                _ => ReceiverShape::Unknown,
            }
        }
        "member_access_expression" => append_member(expr, source, bindings, types),
        "conditional_access_expression" => append_conditional(expr, source, bindings, types),
        "parenthesized_expression" | "checked_expression" => expr
            .named_child(0)
            .map(|child| receiver_shape(child, source, bindings, types))
            .unwrap_or(ReceiverShape::Unknown),
        _ => ReceiverShape::Unknown,
    }
}

fn append_member<'a>(
    expr: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
    types: &[CSharpTypeDeclaration],
) -> ReceiverShape {
    let (Some(base), Some(name)) = (
        expr.child_by_field_name("expression"),
        expr.child_by_field_name("name")
            .and_then(|name| member_name(name, source)),
    ) else {
        return ReceiverShape::Unknown;
    };
    append(
        receiver_shape(base, source, bindings, types),
        name.to_string(),
    )
}

fn append_conditional<'a>(
    expr: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
    types: &[CSharpTypeDeclaration],
) -> ReceiverShape {
    let mut cursor = expr.walk();
    let mut children = expr.named_children(&mut cursor);
    let Some(base) = children.next() else {
        return ReceiverShape::Unknown;
    };
    let Some(binding) = children.next() else {
        return ReceiverShape::Unknown;
    };
    let Some(name) = member_name(binding, source) else {
        return ReceiverShape::Unknown;
    };
    append(
        receiver_shape(base, source, bindings, types),
        name.to_string(),
    )
}

fn enclosing_type_owner(position: usize, types: &[CSharpTypeDeclaration]) -> Option<usize> {
    types
        .iter()
        .filter(|declaration| declaration.start <= position && position < declaration.end)
        .max_by_key(|declaration| declaration.start)
        .map(|declaration| declaration.start)
}

fn append(base: ReceiverShape, name: String) -> ReceiverShape {
    if let ReceiverShape::Direct(shape) = &base {
        if shape.name == "KeyValuePair"
            && shape.qualifier.as_deref() == Some("System.Collections.Generic")
            && shape.arguments.len() == 2
        {
            let index = match name.as_str() {
                "Key" => Some(0),
                "Value" => Some(1),
                _ => None,
            };
            if let Some(index) = index {
                return ReceiverShape::Direct(Rc::new(shape.arguments[index].clone()));
            }
        }
    }
    match base {
        ReceiverShape::Direct(shape) => ReceiverShape::Chain(shape, vec![name]),
        ReceiverShape::Chain(shape, mut path) => {
            path.push(name);
            ReceiverShape::Chain(shape, path)
        }
        ReceiverShape::Member {
            owner,
            member,
            mut path,
            type_fallback,
        } => {
            path.push(name);
            ReceiverShape::Member {
                owner,
                member,
                path,
                type_fallback,
            }
        }
        ReceiverShape::Unknown => ReceiverShape::Unknown,
    }
}

pub(super) fn member_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let node = if node.kind() == "member_binding_expression" {
        let mut cursor = node.walk();
        let child = node.named_children(&mut cursor).next()?;
        child
    } else if node.kind() == "generic_name" {
        let mut cursor = node.walk();
        let child = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "identifier")?;
        child
    } else {
        node
    };
    let name = ident(node, source);
    (!name.is_empty()).then_some(name)
}
