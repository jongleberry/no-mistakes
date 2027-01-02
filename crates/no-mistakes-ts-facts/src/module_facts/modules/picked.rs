//! Type evidence for a possible invocation, never a runtime call edge.
use crate::syntax_helpers::static_property_key_name;
use oxc_ast::{
    ast::{
        BindingPattern, Expression, IdentifierReference, TSSignature, TSType, TSTypeName,
        TSTypeQueryExprName, TSTypeReference,
    },
    AstKind,
};
use oxc_semantic::Semantic;

fn declaration<'a>(id: &IdentifierReference<'_>, semantic: &Semantic<'a>) -> Option<AstKind<'a>> {
    let symbol = semantic
        .scoping()
        .get_reference(id.reference_id.get()?)
        .symbol_id()?;
    Some(semantic.symbol_declaration(symbol).kind())
}

/// Follow the lexical parameter and its property path, so another object
/// with the same member name cannot supply evidence for this invocation.
pub fn picked_call_export(
    callee: &Expression<'_>,
    semantic: &Semantic<'_>,
) -> Option<(String, String)> {
    let member = callee.get_member_expr()?;
    let export = member.static_property_name()?.as_str()?;
    let mut receiver = member.object().get_inner_expression();
    let mut path = Vec::new();
    while let Some(parent) = receiver.get_member_expr() {
        path.push(parent.static_property_name()?.as_str()?);
        receiver = parent.object().get_inner_expression();
    }
    let Expression::Identifier(id) = receiver else {
        return None;
    };
    let AstKind::FormalParameter(param) = declaration(id, semantic)? else {
        return None;
    };
    if !matches!(param.pattern, BindingPattern::BindingIdentifier(_)) {
        return None;
    }
    let ty = &param.type_annotation.as_ref()?.type_annotation;
    let TSType::TSTypeQuery(query) = projected_type(ty, path, export, semantic)? else {
        return None;
    };
    let TSTypeQueryExprName::TSImportType(import) = &query.expr_name else {
        return None;
    };
    (import.qualifier.is_none() && import.type_arguments.is_none()).then(|| {
        (
            crate::ast::js_literal(&import.source).into_owned(),
            export.to_owned(),
        )
    })
}

fn projected_type<'a>(
    mut ty: &'a TSType<'a>,
    mut path: Vec<&str>,
    export: &str,
    semantic: &Semantic<'a>,
) -> Option<&'a TSType<'a>> {
    // A recursive alias may be visited again after consuming a member.
    let mut seen = crate::fx::fx_set();
    let mut selected = false;
    loop {
        match ty {
            TSType::TSTypeReference(reference) if reference.type_arguments.is_some() => {
                let key = path.last().copied().unwrap_or(export);
                ty = selected_source(reference, key, semantic)?;
                selected = true;
            }
            TSType::TSTypeReference(reference) => {
                let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                    return None;
                };
                let AstKind::TSTypeAliasDeclaration(alias) = declaration(name, semantic)? else {
                    return None;
                };
                if !seen.insert((alias.span.start, path.len())) {
                    return None;
                }
                ty = &alias.type_annotation;
            }
            _ if path.is_empty() => return selected.then_some(ty),
            TSType::TSTypeLiteral(object) => {
                let property = path.pop()?;
                ty = object.members.iter().find_map(|signature| {
                    let TSSignature::TSPropertySignature(field) = signature else {
                        return None;
                    };
                    (static_property_key_name(&field.key)?.as_ref() == property)
                        .then_some(&field.type_annotation.as_ref()?.type_annotation)
                })?;
            }
            _ => return None,
        }
    }
}

fn selected_source<'a>(
    reference: &'a TSTypeReference<'a>,
    key: &str,
    semantic: &Semantic<'a>,
) -> Option<&'a TSType<'a>> {
    let TSTypeName::IdentifierReference(name) = &reference.type_name else {
        return None;
    };
    let [source, keys] = reference.type_arguments.as_ref()?.params.as_slice() else {
        return None;
    };
    if declaration(name, semantic).is_some() {
        return None;
    }
    let pick = match name.name.as_str() {
        "Pick" => true,
        "Omit" => false,
        _ => return None,
    };
    // An unknown key set cannot rule out a possible caller.
    super::literal_keys(keys)
        .is_none_or(|keys| keys.iter().any(|name| name == key) == pick)
        .then_some(source)
}
