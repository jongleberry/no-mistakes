use oxc_ast::ast::{TSType, TSTypeName};

pub(super) fn param_is_sql_statement(
    param: &oxc_ast::ast::FormalParameter<'_>,
    bindings: &std::collections::HashSet<String>,
) -> bool {
    let Some(annotation) = &param.type_annotation else {
        return false;
    };
    may_be_sql_statement(&annotation.type_annotation, bindings)
}

fn may_be_sql_statement(ty: &TSType<'_>, bindings: &std::collections::HashSet<String>) -> bool {
    match ty {
        TSType::TSUnionType(union) => union
            .types
            .iter()
            .any(|ty| may_be_sql_statement(ty, bindings)),
        TSType::TSParenthesizedType(inner) => {
            may_be_sql_statement(&inner.type_annotation, bindings)
        }
        TSType::TSTypeReference(reference) => matches!(
            &reference.type_name,
            TSTypeName::IdentifierReference(identifier) if bindings.contains(identifier.name.as_str())
        ),
        _ => false,
    }
}
