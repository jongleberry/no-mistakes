use super::parse_helpers::{clean_ident, qualified_type_name};
use super::types::{Argument, ArgumentValue, CSharpCallKind};
use tree_sitter::Node;

pub(super) fn arguments(node: Node<'_>, source: &str) -> Vec<Argument> {
    let mut cursor = node.walk();
    let Some(list) = node
        .named_children(&mut cursor)
        .find(|n| n.kind() == "argument_list")
    else {
        return Vec::new();
    };
    let mut args = list.walk();
    list.named_children(&mut args)
        .filter(|a| a.kind() == "argument")
        .map(|a| {
            let name = a
                .child_by_field_name("name")
                .map(|n| clean_ident(&source[n.byte_range()]));
            let mut cursor = a.walk();
            let value = a
                .children(&mut cursor)
                .filter(|n| !n.is_extra())
                .last()
                .map_or(ArgumentValue::Unknown, |n| argument_value(n, source));
            Argument {
                name,
                value,
                mode: super::parse_helpers::passing_mode(a, source),
            }
        })
        .collect()
}

pub(super) fn construction(node: Node<'_>, source: &str) -> (String, CSharpCallKind) {
    if node.kind() == "constructor_initializer" {
        let mut cursor = node.walk();
        for keyword in node.children(&mut cursor) {
            let member = ".ctor".to_string();
            match keyword.kind() {
                "this" => {
                    return (
                        "this".into(),
                        CSharpCallKind::Member {
                            receiver_chain: vec![],
                            receiver_created_type: None,
                            literal_type: None,
                            is_this: true,
                            member,
                        },
                    )
                }
                "base" => {
                    return (
                        "base".into(),
                        base_type(node, source).map_or(CSharpCallKind::Unknown, |owner| {
                            CSharpCallKind::Base { owner, member }
                        }),
                    )
                }
                _ => {}
            }
        }
    }
    if let Some(type_name) = construction_type(node, source) {
        return (type_name.clone(), CSharpCallKind::Construct { type_name });
    }
    let kind = node
        .parent()
        .filter(|p| p.kind() == "assignment_expression")
        .and_then(|p| p.child_by_field_name("left"))
        .filter(|n| n.kind() == "identifier")
        .map_or(CSharpCallKind::Unknown, |n| CSharpCallKind::Assign {
            name: clean_ident(&source[n.byte_range()]),
        });
    (source[node.byte_range()].trim().to_string(), kind)
}

fn construction_type(node: Node<'_>, source: &str) -> Option<String> {
    let ty = if node.kind() == "implicit_object_creation_expression" {
        let parent = node.parent()?;
        match parent.kind() {
            "variable_declarator" => parent.parent()?.child_by_field_name("type"),
            "return_statement" => {
                let mut owner = parent.parent()?;
                while !matches!(
                    owner.kind(),
                    "method_declaration" | "local_function_statement"
                ) {
                    if matches!(
                        owner.kind(),
                        "lambda_expression"
                            | "anonymous_method_expression"
                            | "accessor_declaration"
                    ) {
                        return None;
                    }
                    owner = owner.parent()?;
                }
                return result_type(owner, source);
            }
            "property_declaration" => parent.child_by_field_name("type"),
            "arrow_expression_clause" => {
                let owner = parent.parent()?;
                return result_type(owner, source);
            }
            _ => None,
        }
    } else {
        node.child_by_field_name("type")
    };
    qualified_type_name(ty?, source)
}

pub(super) fn runtime_dispatch(node: Node<'_>, source: &str) -> bool {
    if super::access::in_interface(node) && !super::access::is_static(node, source) {
        return true;
    }
    let mut cursor = node.walk();
    let dispatch = node.named_children(&mut cursor).any(|n| {
        n.kind() == "modifier"
            && matches!(&source[n.byte_range()], "virtual" | "abstract" | "override")
    });
    dispatch
}

pub(super) fn base_type(mut node: Node<'_>, source: &str) -> Option<String> {
    while let Some(parent) = node.parent() {
        if matches!(parent.kind(), "class_declaration" | "record_declaration") {
            let mut cursor = parent.walk();
            let list = parent
                .named_children(&mut cursor)
                .find(|c| c.kind() == "base_list")?;
            return qualified_type_name(list.named_child(0)?, source);
        }
        node = parent;
    }
    None
}

pub(super) fn argument_value(node: Node<'_>, source: &str) -> ArgumentValue {
    let text = &source[node.byte_range()];
    match node.kind() {
        "string_literal" | "verbatim_string_literal" | "raw_string_literal" => {
            ArgumentValue::Exact("string")
        }
        "integer_literal" if text.parse::<i32>().is_ok() => ArgumentValue::Exact("int"),
        "boolean_literal" => ArgumentValue::Exact("bool"),
        "character_literal" => ArgumentValue::Exact("char"),
        "identifier" => ArgumentValue::Binding(clean_ident(text)),
        "binary_expression"
            if node
                .child_by_field_name("operator")
                .is_some_and(|op| matches!(op.kind(), "+" | "-" | "*" | "/" | "%"))
                && ["left", "right"].iter().all(|side| {
                    node.child_by_field_name(side).is_some_and(|n| {
                        n.kind() == "integer_literal"
                            && source[n.byte_range()].parse::<i32>().is_ok()
                    })
                }) =>
        {
            ArgumentValue::Exact("int")
        }
        _ => ArgumentValue::Unknown,
    }
}

fn result_type(owner: Node<'_>, source: &str) -> Option<String> {
    let ty = owner
        .child_by_field_name("returns")
        .or_else(|| owner.child_by_field_name("type"))?;
    let mut cursor = owner.walk();
    if !owner
        .named_children(&mut cursor)
        .any(|n| n.kind() == "modifier" && &source[n.byte_range()] == "async")
    {
        return qualified_type_name(ty, source);
    }
    // The target of new(...) in an async return is the result inside the task.
    let generic = ty.child_by_field_name("name").unwrap_or(ty);
    let mut cursor = generic.walk();
    let args = generic
        .named_children(&mut cursor)
        .find(|n| n.kind() == "type_argument_list")?;
    if args.named_child_count() != 1 {
        return None;
    }
    qualified_type_name(args.named_child(0)?, source)
}
