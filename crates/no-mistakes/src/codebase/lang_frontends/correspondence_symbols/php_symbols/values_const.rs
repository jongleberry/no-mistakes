use super::super::{qualified, text};
use super::children;
use crate::codebase::lang_frontends::facts::SubjectSymbols;
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(in super::super) fn record_declarations(
    node: Node<'_>,
    source: &str,
    namespace: &str,
    imported_functions: &BTreeMap<String, String>,
    symbols: &mut SubjectSymbols,
) {
    match node.kind() {
        "function_definition" => {
            if let Some(name) = node.child_by_field_name("name") {
                symbols
                    .php_function_declarations
                    .insert(qualified(namespace, text(name, source)));
            }
        }
        "const_declaration" => {
            if std::iter::successors(node.parent(), |n| n.parent())
                .any(|a| a.kind() == "declaration_list")
            {
                return;
            }
            for elem in children(node).filter(|part| part.kind() == "const_element") {
                if let Some(name) = children(elem).next().filter(|n| n.kind() == "name") {
                    symbols
                        .php_const_declarations
                        .insert(super::constant_name(super::spelling(
                            namespace,
                            text(name, source),
                        )));
                }
            }
        }
        "function_call_expression" => {
            if let Some(name) = defined_const(node, source, imported_functions) {
                symbols.php_const_declarations.insert(name);
            }
        }
        _ => {}
    }
}

fn defined_const(
    call: Node<'_>,
    source: &str,
    imported_functions: &BTreeMap<String, String>,
) -> Option<String> {
    let func = call.child_by_field_name("function")?;
    let raw_func = text(func, source);
    let is_define = (func.kind() == "name"
        && raw_func.eq_ignore_ascii_case("define")
        && !imported_functions.contains_key("define"))
        || (func.kind() == "qualified_name" && raw_func.eq_ignore_ascii_case("\\define"));
    if !is_define {
        return None;
    }
    let arg = super::super::phpunit::class_argument(
        call.child_by_field_name("arguments")?,
        &["constant_name"],
        source,
    )?;
    super::super::phpunit::static_qualified_name(arg, source).map(super::constant_name)
}

pub(super) fn is_const_reference(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if matches!(
        parent.kind(),
        "class_declaration"
            | "interface_declaration"
            | "trait_declaration"
            | "enum_declaration"
            | "function_definition"
            | "method_declaration"
            | "namespace_definition"
            | "namespace_name"
            | "namespace_use_declaration"
            | "namespace_use_clause"
            | "namespace_use_group_clause"
            | "use_declaration"
            | "use_as_clause"
            | "use_instead_of_clause"
            | "use_list"
            | "named_label_statement"
            | "goto_statement"
            | "declare_directive"
            | "variable_name"
            | "attribute"
            | "object_creation_expression"
            | "class_constant_access_expression"
            | "scoped_call_expression"
            | "scoped_property_access_expression"
            | "base_clause"
            | "class_interface_clause"
            | "named_type"
            | "primitive_type"
            | "union_type"
            | "intersection_type"
            | "disjunctive_normal_form_type"
            | "optional_type"
            | "type_list"
            | "relative_name"
            | "qualified_name"
            | "visibility_modifier"
            | "static_modifier"
            | "abstract_modifier"
            | "final_modifier"
            | "readonly_modifier"
            | "var_modifier"
            | "reference_modifier"
    ) {
        return false;
    }
    if parent.kind() == "const_element" && children(parent).next() == Some(node) {
        return false;
    }
    if matches!(
        parent.kind(),
        "enum_case"
            | "member_access_expression"
            | "nullsafe_member_access_expression"
            | "member_call_expression"
            | "nullsafe_member_call_expression"
            | "argument"
    ) && parent.child_by_field_name("name") == Some(node)
    {
        return false;
    }
    if parent.kind() == "function_call_expression"
        && parent.child_by_field_name("function") == Some(node)
    {
        return false;
    }
    !(parent.kind() == "binary_expression"
        && parent
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "instanceof")
        && parent.child_by_field_name("right") == Some(node))
}
