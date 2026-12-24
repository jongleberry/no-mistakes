use super::parse_helpers::{callable_ident_name, callable_type_arity};
use super::parse_receiver::extract_receiver;
use super::types::CSharpCallKind;
use tree_sitter::Node;

pub(super) fn extract_conditional_call(func: Node<'_>, source: &str) -> (CSharpCallKind, usize) {
    let mut cursor = func.walk();
    let res = func
        .named_children(&mut cursor)
        .find(|c| c.kind() == "member_binding_expression")
        .map_or((CSharpCallKind::Unknown, 0), |b| {
            extract_member_binding_call(func, b, source)
        });
    res
}

pub(super) fn extract_member_binding_call(
    cond_access: Node<'_>,
    binding: Node<'_>,
    source: &str,
) -> (CSharpCallKind, usize) {
    let (Some(cond), Some(name_node)) = (
        cond_access.child_by_field_name("condition"),
        binding.child_by_field_name("name"),
    ) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let Some(member) = callable_ident_name(name_node, source) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let (receiver_chain, receiver_created_type, is_this) = extract_receiver(cond, source);
    (
        CSharpCallKind::Member {
            receiver_chain,
            receiver_created_type,
            is_this,
            member,
        },
        callable_type_arity(name_node),
    )
}

pub(super) fn extract_conditional_invocation(
    func: Node<'_>,
    nearest: Node<'_>,
    outermost: Node<'_>,
    source: &str,
) -> (CSharpCallKind, usize) {
    if !matches!(
        func.kind(),
        "member_binding_expression" | "member_access_expression"
    ) {
        return (CSharpCallKind::Unknown, 0);
    }
    let Some(name_node) = func.child_by_field_name("name") else {
        return (CSharpCallKind::Unknown, 0);
    };
    let Some(member) = callable_ident_name(name_node, source) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let mut binding_chain = if func.kind() == "member_access_expression" {
        let Some(expr) = func.child_by_field_name("expression") else {
            return (CSharpCallKind::Unknown, 0);
        };
        let Some(chain) = conditional_binding_chain(expr, source) else {
            return (CSharpCallKind::Unknown, 0);
        };
        chain
    } else {
        Vec::new()
    };
    let Some((mut receiver_chain, receiver_created_type, is_this)) =
        conditional_receiver_chain(nearest, outermost, source)
    else {
        return (CSharpCallKind::Unknown, 0);
    };
    receiver_chain.append(&mut binding_chain);
    (
        CSharpCallKind::Member {
            receiver_chain,
            receiver_created_type,
            is_this,
            member,
        },
        callable_type_arity(name_node),
    )
}

fn conditional_receiver_chain(
    nearest: Node<'_>,
    outermost: Node<'_>,
    source: &str,
) -> Option<(Vec<String>, Option<String>, bool)> {
    let cond = outermost.child_by_field_name("condition")?;
    let (mut receiver_chain, receiver_created_type, is_this) = extract_receiver(cond, source);
    if receiver_chain.is_empty() && receiver_created_type.is_none() && !is_this {
        return None;
    }
    let mut nested = Vec::new();
    let mut current = nearest;
    while current != outermost {
        if current.kind() != "conditional_access_expression" {
            return None;
        }
        nested.push(current);
        current = current.parent()?;
    }
    for access in nested.into_iter().rev() {
        let mut chain =
            conditional_binding_chain(access.child_by_field_name("condition")?, source)?;
        receiver_chain.append(&mut chain);
    }
    Some((receiver_chain, receiver_created_type, is_this))
}

fn conditional_binding_chain(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    match node.kind() {
        "member_binding_expression" => node
            .child_by_field_name("name")
            .and_then(|name| callable_ident_name(name, source))
            .map(|name| vec![name]),
        "member_access_expression" => {
            let mut chain =
                conditional_binding_chain(node.child_by_field_name("expression")?, source)?;
            chain.push(callable_ident_name(
                node.child_by_field_name("name")?,
                source,
            )?);
            Some(chain)
        }
        "postfix_unary_expression" => {
            let child = {
                let mut cursor = node.walk();
                let child = node.named_children(&mut cursor).next()?;
                child
            };
            conditional_binding_chain(child, source)
        }
        _ => None,
    }
}
