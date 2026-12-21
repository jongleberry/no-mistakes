//! Lexical bindings and syntax predicates for the export walker: a local, parameter or member that
//! shares a type's name must not count as a use of that type.
use super::csharp_exports_helpers::{clean_ident, strip_generics, text};
use std::collections::HashSet;
use tree_sitter::Node;

pub(super) fn is_scope(kind: &str) -> bool {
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
            | "class_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "record_declaration"
    )
}

/// Names bound directly in `root`'s scope, hoisted because C# scopes a local over its whole block.
pub(super) fn collect_binders(root: Node<'_>, src: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    if root.kind() == "foreach_statement" {
        if let Some(left) = root
            .child_by_field_name("left")
            .filter(|n| n.kind() == "identifier")
        {
            out.insert(clean_ident(text(left, src)));
        }
    }
    let mut stack = named_children(root);
    while let Some(node) = stack.pop() {
        if let Some(name) = binder_name(node, src) {
            out.insert(name);
        }
        if !is_scope(node.kind()) {
            stack.extend(named_children(node));
        }
    }
    out
}

fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    let children = node.named_children(&mut cursor).collect();
    children
}

fn binder_name(node: Node<'_>, src: &str) -> Option<String> {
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
        | "property_declaration"
        | "tuple_element" => node.child_by_field_name("name")?,
        "single_variable_designation" | "let_clause" => named_children(node)
            .into_iter()
            .find(|n| n.kind() == "identifier")?,
        "implicit_parameter" => node,
        _ => return None,
    };
    let name = clean_ident(text(ident, src));
    // `Color Color`: the name is also the declared type, so a use is ambiguous and stays a use.
    (!name.is_empty() && declared_type(node, src).is_none_or(|ty| ty != name)).then_some(name)
}

fn declared_type(node: Node<'_>, src: &str) -> Option<String> {
    let owner = if node.kind() == "variable_declarator" {
        node.parent()?
    } else {
        node
    };
    let ty = owner.child_by_field_name("type")?;
    Some(strip_generics(text(ty, src)))
}

/// Type-argument count of a `generic_name`, counting the commas of an unbound `Cache<,>`.
pub(super) fn generic_arity(generic: Node<'_>, src: &str) -> usize {
    let Some(list) = named_children(generic)
        .into_iter()
        .find(|n| n.kind() == "type_argument_list")
    else {
        return 0;
    };
    match list.named_child_count() {
        0 => text(list, src).matches(',').count() + 1,
        count => count,
    }
}

/// `Lib.Widget.Create` reads as a dotted path of plain names, never a call or index.
pub(super) fn pure_path(node: Node<'_>) -> bool {
    match node.kind() {
        "identifier" | "generic_name" => true,
        "member_access_expression" | "qualified_name" => {
            let mut cursor = node.walk();
            let all = node.named_children(&mut cursor).all(pure_path);
            all
        }
        _ => false,
    }
}

/// The symbol an `#if` tests and whether the branch needs it true: `!(A)` flips, anything else is unknown.
pub(super) fn branch_condition(mut test: Node<'_>, src: &str) -> (String, bool) {
    let mut positive = true;
    while matches!(test.kind(), "unary_expression" | "parenthesized_expression") {
        positive ^= test.kind() == "unary_expression";
        let Some(inner) = test.named_child(0) else {
            break;
        };
        test = inner;
    }
    match test.kind() {
        "identifier" | "boolean_literal" => (text(test, src).to_owned(), positive),
        _ => (String::new(), positive),
    }
}
