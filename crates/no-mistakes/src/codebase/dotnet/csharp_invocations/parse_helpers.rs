use super::types::{
    CSharpFileInvocations, CSharpLocalBinding, CSharpLocalKind, CSharpNamespaceUsing,
    CSharpStaticUsing, CSharpUsingAlias,
};
use tree_sitter::Node;

pub(super) fn clean_ident(raw: &str) -> String {
    raw.trim().trim_start_matches('@').to_string()
}

pub(super) fn callable_type_arity(node: Node<'_>) -> usize {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(child.kind(), "type_argument_list" | "type_parameter_list") {
            let mut inner = child.walk();
            return child.named_children(&mut inner).count();
        }
    }
    0
}

pub(super) fn callable_ident_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let name = clean_ident(&source[node.byte_range()]);
            (!name.is_empty()).then_some(name)
        }
        "generic_name" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "identifier")
                .map(|c| clean_ident(&source[c.byte_range()]))
                .filter(|s| !s.is_empty());
            found
        }
        _ => None,
    }
}

pub(super) fn qualified_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let name = clean_ident(&source[node.byte_range()]);
            (name != "var" && !name.is_empty()).then_some(name)
        }
        "generic_name" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "identifier")
                .map(|c| clean_ident(&source[c.byte_range()]))
                .filter(|s| !s.is_empty());
            found
        }
        "nullable_type" => node
            .named_child(0)
            .and_then(|c| qualified_type_name(c, source)),
        "qualified_name" | "alias_qualified_name" => {
            let left = node
                .child_by_field_name("qualifier")
                .or_else(|| node.child_by_field_name("alias"))
                .and_then(|n| qualified_type_name(n, source));
            let right = node
                .child_by_field_name("name")
                .and_then(|n| qualified_type_name(n, source))?;
            match left {
                Some(prefix) if prefix != "global" => Some(format!("{prefix}.{right}")),
                _ => Some(right),
            }
        }
        _ => None,
    }
}

pub(super) fn record_using_directive(
    node: Node<'_>,
    source: &str,
    enclosing_namespace: Option<String>,
    out: &mut CSharpFileInvocations,
) {
    let mut cursor = node.walk();
    let is_global = node.children(&mut cursor).any(|c| c.kind() == "global");
    let mut static_cursor = node.walk();
    let is_static = node.children(&mut static_cursor).any(|c| c.kind() == "static");
    let mut eq_cursor = node.walk();
    let has_equals = node.children(&mut eq_cursor).any(|c| c.kind() == "=");
    let mut named = node.walk();
    let parts: Vec<Node<'_>> = node.named_children(&mut named).filter(|c| !c.is_extra()).collect();
    if has_equals && parts.len() >= 2 {
        let alias = clean_ident(&source[parts[0].byte_range()]);
        if let Some(target) = qualified_type_name(*parts.last().expect("non-empty"), source) {
            if !alias.is_empty() {
                out.using_aliases.push(CSharpUsingAlias { alias, target, enclosing_namespace, is_global });
            }
        }
    } else if is_static {
        if let Some(target) = parts.last().and_then(|n| qualified_type_name(*n, source)) {
            out.static_usings.push(CSharpStaticUsing { target, enclosing_namespace, is_global });
        }
    } else if let Some(namespace) = parts.last().and_then(|n| qualified_type_name(*n, source)) {
        out.namespace_usings.push(CSharpNamespaceUsing { namespace, enclosing_namespace, is_global });
    }
}

pub(super) fn parameter_signature(node: Node<'_>, source: &str) -> String {
    let mut cursor = node.walk();
    let Some(list) = node.named_children(&mut cursor).find(|c| c.kind() == "parameter_list") else {
        return String::new();
    };
    let mut p_cursor = list.walk();
    list.named_children(&mut p_cursor)
        .filter(|c| c.kind() == "parameter")
        .map(|p| {
            p.child_by_field_name("type")
                .map(|t| source[t.byte_range()].split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_else(|| "_".to_string())
        })
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn record_variable_declaration(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    let explicit_ty = node
        .child_by_field_name("type")
        .and_then(|n| qualified_type_name(n, source));
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name_node) = child.child_by_field_name("name") else {
            continue;
        };
        let name = clean_ident(&source[name_node.byte_range()]);
        if name.is_empty() {
            continue;
        }
        let inferred = explicit_ty.clone().or_else(|| initializer_created_type(child, source));
        locals.push(CSharpLocalBinding {
            block_id, name, kind: CSharpLocalKind::Value { type_name: inferred },
            declared_at: child.start_byte(), is_member: false,
        });
    }
}

pub(super) fn initializer_created_type(node: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "object_creation_expression" {
            return child.child_by_field_name("type").and_then(|n| qualified_type_name(n, source));
        }
        if matches!(child.kind(), "equals_value_clause" | "parenthesized_expression" | "await_expression") {
            if let Some(found) = initializer_created_type(child, source) {
                return Some(found);
            }
        }
    }
    None
}

pub(super) fn record_parameters(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "parameter_list" {
            let mut p_cursor = child.walk();
            for param in child.named_children(&mut p_cursor).filter(|p| p.kind() == "parameter") {
                let ty = param.child_by_field_name("type").and_then(|t| qualified_type_name(t, source));
                if let Some(name) = param.child_by_field_name("name").map(|n| clean_ident(&source[n.byte_range()])).filter(|s| !s.is_empty()) {
                    locals.push(CSharpLocalBinding {
                        block_id, name, kind: CSharpLocalKind::Value { type_name: ty },
                        declared_at: param.start_byte(), is_member: false,
                    });
                }
            }
        } else if child.kind() == "identifier" && node.kind() == "lambda_expression" {
            let name = clean_ident(&source[child.byte_range()]);
            if !name.is_empty() {
                locals.push(CSharpLocalBinding {
                    block_id, name, kind: CSharpLocalKind::Value { type_name: None },
                    declared_at: child.start_byte(), is_member: false,
                });
            }
        }
    }
}
