use super::{clean_ident, extract_type_name, Node};

pub(super) fn is_shadowed_by_local(expr: Node<'_>, owner: Node<'_>, source: &str) -> bool {
    let target = clean_ident(expr, source);
    let mut cur = expr.parent();
    while let Some(node) = cur {
        if node.id() == owner.id() {
            break;
        }
        if node.kind() == "accessor_declaration" && target == "value" {
            return true;
        }
        if is_scope(node.kind()) && scope_binds(node, &target, source) {
            return true;
        }
        cur = node.parent();
    }
    false
}

fn is_scope(kind: &str) -> bool {
    matches!(
        kind,
        "block"
            | "method_declaration"
            | "constructor_declaration"
            | "local_function_statement"
            | "lambda_expression"
            | "anonymous_method_expression"
            | "for_statement"
            | "foreach_statement"
            | "using_statement"
            | "switch_section"
            | "catch_clause"
            | "query_expression"
    )
}

fn scope_binds(root: Node<'_>, target: &str, source: &str) -> bool {
    if root.kind() == "foreach_statement" {
        if let Some(left) = root
            .child_by_field_name("left")
            .filter(|n| n.kind() == "identifier")
        {
            if clean_ident(left, source) == target {
                return true;
            }
        }
    }
    let mut stack: Vec<Node<'_>> = root.named_children(&mut root.walk()).collect();
    while let Some(node) = stack.pop() {
        if let Some(name) = binder_name(node, source) {
            if name == target {
                return true;
            }
        }
        if !is_scope(node.kind()) {
            stack.extend(node.named_children(&mut node.walk()));
        }
    }
    false
}

fn binder_name(node: Node<'_>, source: &str) -> Option<String> {
    let ident = match node.kind() {
        "variable_declarator"
        | "parameter"
        | "catch_declaration"
        | "declaration_expression"
        | "declaration_pattern"
        | "recursive_pattern"
        | "from_clause"
        | "local_function_statement"
        | "method_declaration"
        | "tuple_element" => node.child_by_field_name("name")?,
        "single_variable_designation" | "let_clause" => node
            .named_children(&mut node.walk())
            .find(|n| n.kind() == "identifier")?,
        "implicit_parameter" => node,
        _ => return None,
    };
    let name = clean_ident(ident, source);
    (!name.is_empty()).then_some(name)
}

pub(super) fn in_static_context(expr: Node<'_>, owner: Node<'_>, source: &str) -> bool {
    let mut cur = expr.parent();
    while let Some(node) = cur {
        if node.id() == owner.id() {
            break;
        }
        if matches!(
            node.kind(),
            "method_declaration"
                | "property_declaration"
                | "constructor_declaration"
                | "local_function_statement"
                | "field_declaration"
        ) && has_static_modifier(node, source)
        {
            return true;
        }
        cur = node.parent();
    }
    false
}

pub(super) fn has_static_modifier(node: Node<'_>, source: &str) -> bool {
    node.named_children(&mut node.walk())
        .any(|c| c.kind() == "modifier" && &source[c.byte_range()] == "static")
}

pub(super) fn is_type_parameter(name: &str, owner: Node<'_>, source: &str) -> bool {
    let mut cur = Some(owner);
    while let Some(node) = cur {
        if matches!(
            node.kind(),
            "class_declaration"
                | "struct_declaration"
                | "interface_declaration"
                | "record_declaration"
        ) {
            if let Some(list) = node
                .named_children(&mut node.walk())
                .find(|c| c.kind() == "type_parameter_list")
            {
                if list
                    .named_children(&mut list.walk())
                    .filter(|p| p.kind() == "type_parameter")
                    .any(|p| {
                        p.child_by_field_name("name")
                            .or_else(|| {
                                p.named_children(&mut p.walk())
                                    .find(|c| c.kind() == "identifier")
                            })
                            .is_some_and(|n| clean_ident(n, source) == name)
                    })
                {
                    return true;
                }
            }
        }
        cur = node.parent();
    }
    false
}

pub(super) fn is_conditional(node: Node<'_>) -> bool {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if matches!(
            parent.kind(),
            "preproc_if" | "preproc_elif" | "preproc_else"
        ) {
            return true;
        }
        cur = parent.parent();
    }
    false
}

pub(super) fn conditional_access_target<'a>(
    node: Node<'a>,
    source: &str,
) -> Option<(Node<'a>, String)> {
    let cond = node.child_by_field_name("condition")?;
    let mut cursor = node.walk();
    let binding = node.named_children(&mut cursor).find_map(|c| {
        if c.kind() == "member_binding_expression" {
            Some(c)
        } else if c.kind() == "invocation_expression" {
            c.child_by_field_name("function")
                .filter(|f| f.kind() == "member_binding_expression")
        } else {
            None
        }
    })?;
    let name = binding.child_by_field_name("name")?;
    let member = if name.kind() == "generic_name" {
        extract_type_name(name, source)?
    } else {
        clean_ident(name, source)
    };
    (!member.is_empty()).then_some((cond, member))
}
