use super::parse_helpers::{
    callable_ident_name, callable_type_arity, clean_ident, qualified_type_name,
};
use super::types::CSharpCallKind;
use tree_sitter::Node;

pub(super) fn extract_member_call(func: Node<'_>, source: &str) -> (CSharpCallKind, usize) {
    let (Some(name_node), Some(expr)) = (
        func.child_by_field_name("name"),
        func.child_by_field_name("expression"),
    ) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let Some(member) = callable_ident_name(name_node, source) else {
        return (CSharpCallKind::Unknown, 0);
    };
    if expr.kind() == "base" {
        let kind = super::parse_arguments::base_type(expr, source).map_or(
            CSharpCallKind::Unknown,
            |owner| CSharpCallKind::Base { owner, member },
        );
        return (kind, callable_type_arity(name_node));
    }
    let (receiver_chain, receiver_created_type, is_this) = extract_receiver(expr, source);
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

pub(super) fn extract_receiver(
    expr: Node<'_>,
    source: &str,
) -> (Vec<String>, Option<String>, bool) {
    match expr.kind() {
        "this" | "this_expression" => (Vec::new(), None, true),
        "identifier" | "generic_name" => (
            qualified_type_name(expr, source).into_iter().collect(),
            None,
            false,
        ),
        "object_creation_expression" => {
            let ty = expr
                .child_by_field_name("type")
                .and_then(|n| qualified_type_name(n, source));
            (Vec::new(), ty, false)
        }
        "member_access_expression" | "conditional_access_expression" => {
            let mut chain = Vec::new();
            let mut cur = expr;
            loop {
                if cur.kind() == "member_access_expression" {
                    if let Some(name) = cur
                        .child_by_field_name("name")
                        .and_then(|n| qualified_type_name(n, source))
                    {
                        chain.push(name);
                    }
                    let Some(next) = cur.child_by_field_name("expression") else {
                        break;
                    };
                    cur = next;
                } else if cur.kind() == "conditional_access_expression" {
                    let mut c = cur.walk();
                    if let Some(name) = cur
                        .named_children(&mut c)
                        .find(|n| n.kind() == "member_binding_expression")
                        .and_then(|b| b.child_by_field_name("name"))
                        .and_then(|n| qualified_type_name(n, source))
                    {
                        chain.push(name);
                    }
                    let Some(next) = cur.child_by_field_name("condition") else {
                        break;
                    };
                    cur = next;
                } else {
                    break;
                }
            }
            if let Some(name) = qualified_type_name(cur, source) {
                chain.push(name);
            } else if matches!(cur.kind(), "this" | "this_expression") {
                chain.reverse();
                return (chain, None, true);
            } else {
                return (Vec::new(), None, false);
            }
            chain.reverse();
            (chain, None, false)
        }
        _ => match super::parse_arguments::argument_value(expr, source) {
            super::types::ArgumentValue::Exact(ty) => (Vec::new(), Some(ty.into()), false),
            _ => (Vec::new(), None, false),
        },
    }
}

pub(super) fn csharp_node_scope(
    node: Node<'_>,
    source: &str,
    scopes: &crate::fx::FxHashMap<usize, &str>,
) -> (Option<String>, bool) {
    let mut parts: Vec<String> = Vec::new();
    let mut inside_body = false;
    let mut saw_namespace = false;
    let mut current = node.parent();
    while let Some(parent) = current {
        match parent.kind() {
            "block" | "declaration_list" | "arrow_expression_clause" => inside_body = true,
            "method_declaration" | "local_function_statement" | "constructor_declaration" => {
                if let Some(scope) = scopes.get(&parent.id()) {
                    return (Some((*scope).to_owned()), false);
                }
            }
            "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration" => {
                if let Some(n) = parent.child_by_field_name("name") {
                    let name = clean_ident(&source[n.byte_range()]);
                    parts.push(super::parse_helpers::type_with_arity(name, parent));
                }
            }
            "namespace_declaration" | "file_scoped_namespace_declaration" => {
                if let Some(n) = parent
                    .child_by_field_name("name")
                    .and_then(|n| qualified_type_name(n, source))
                {
                    parts.push(n);
                    saw_namespace = true;
                }
            }
            "compilation_unit" if !saw_namespace => {
                let mut cursor = parent.walk();
                for child in parent.named_children(&mut cursor) {
                    if child.kind() == "file_scoped_namespace_declaration" {
                        if let Some(n) = child
                            .child_by_field_name("name")
                            .and_then(|n| qualified_type_name(n, source))
                        {
                            parts.push(n);
                        }
                        break;
                    }
                }
            }
            "using_directive" => return (None, true),
            _ => {}
        }
        current = parent.parent();
    }
    if parts.is_empty() {
        return (None, true);
    }
    parts.reverse();
    (Some(parts.join(".")), !inside_body)
}
