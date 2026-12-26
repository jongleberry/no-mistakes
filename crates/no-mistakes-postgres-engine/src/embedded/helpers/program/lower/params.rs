//! Parameter lists: plain names, and one level of object destructuring.

use super::super::{Expr, Field, Param};
use super::compound::static_key;
use super::{expr, Scope};
use oxc_ast::ast::{
    BindingPattern, BindingProperty, Expression, FormalParameter, FormalParameters, TSSignature,
    TSType, TSTypeName,
};
use std::collections::HashSet;

pub(super) fn lower(
    scope: &mut Scope<'_, '_>,
    params: &FormalParameters<'_>,
) -> Option<Vec<Param>> {
    if params.rest.is_some() {
        return None;
    }
    // Every name is in scope before the first default is lowered.
    for param in &params.items {
        match &param.pattern {
            BindingPattern::BindingIdentifier(ident) => declare(scope, ident.name.as_str())?,
            BindingPattern::ObjectPattern(object) if object.rest.is_none() => {
                for property in &object.properties {
                    declare(scope, bound(property)?.0)?;
                }
            }
            _ => return None,
        }
    }
    params.items.iter().map(|item| param(scope, item)).collect()
}

fn declare(scope: &mut Scope<'_, '_>, name: &str) -> Option<()> {
    if scope.declared.iter().any(|declared| declared == name) {
        return None;
    }
    scope.declared.push(name.to_string());
    scope.params.push(name.to_string());
    Some(())
}

fn param(scope: &mut Scope<'_, '_>, param: &FormalParameter<'_>) -> Option<Param> {
    let annotation = param
        .type_annotation
        .as_ref()
        .map(|annotation| &annotation.type_annotation);
    let types = scope.ctx.builder_types;
    let default = param
        .initializer
        .as_ref()
        .map(|default| expr::lower(scope, default));
    let (name, fields) = match &param.pattern {
        BindingPattern::ObjectPattern(object) => {
            let fields = object
                .properties
                .iter()
                .map(|property| field(scope, property, annotation))
                .collect::<Option<Vec<_>>>()?;
            (String::new(), Some(fields))
        }
        pattern => (pattern.get_identifier_name()?.to_string(), None),
    };
    Some(Param {
        name,
        builder: fields.is_none() && annotation.is_some_and(|ty| is_builder(ty, types)),
        scalar: annotation.is_some_and(is_scalar),
        array: annotation.is_some_and(is_scalar_array),
        default,
        fields,
    })
}

fn field(
    scope: &mut Scope<'_, '_>,
    property: &BindingProperty<'_>,
    annotation: Option<&TSType<'_>>,
) -> Option<Field> {
    let key = static_key(&property.key)?;
    let (name, default) = bound(property)?;
    let default = default.map(|default| expr::lower(scope, default));
    let member = annotation.and_then(|ty| member_type(ty, &key));
    let typed = member.is_some_and(|ty| may_be_builder(ty, scope.ctx.builder_types));
    let builds = matches!(
        default,
        Some(Expr::Sql(..) | Expr::RawSql(..) | Expr::Append(..) | Expr::Call(..))
    );
    Some(Field {
        key,
        name: name.to_string(),
        builder: typed || builds,
        scalar: member.is_some_and(is_scalar),
        array: member.is_some_and(is_scalar_array),
        default,
    })
}

/// The one name a property binds, and its default.
fn bound<'b, 'a>(
    property: &'b BindingProperty<'a>,
) -> Option<(&'b str, Option<&'b Expression<'a>>)> {
    let (pattern, default) = match &property.value {
        BindingPattern::AssignmentPattern(assignment) => {
            (&assignment.left, Some(&assignment.right))
        }
        pattern => (pattern, None),
    };
    let BindingPattern::BindingIdentifier(ident) = pattern else {
        return None;
    };
    Some((ident.name.as_str(), default))
}

fn is_builder(ty: &TSType<'_>, types: &HashSet<String>) -> bool {
    let TSType::TSTypeReference(reference) = ty else {
        return false;
    };
    matches!(
        &reference.type_name,
        TSTypeName::IdentifierReference(name) if types.contains(name.name.as_str())
    )
}

/// A primitive type, so a value of it can never be or hold SQL. Type
/// references stay unknown: an enum or alias may be scalar, but the local
/// module does not prove that here.
fn is_scalar(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSBigIntKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSStringKeyword(_)
        | TSType::TSSymbolKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSLiteralType(_)
        | TSType::TSTemplateLiteralType(_) => true,
        TSType::TSUnionType(union) => union.types.iter().all(is_scalar),
        TSType::TSParenthesizedType(inner) => is_scalar(&inner.type_annotation),
        _ => false,
    }
}

/// An array of primitives. No element can be or hold SQL, so the array binds
/// as one value, but it stays a container: a helper that reads or passes it
/// on is not decided by the annotation.
fn is_scalar_array(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSArrayType(array) => is_scalar(&array.element_type),
        TSType::TSParenthesizedType(inner) => is_scalar_array(&inner.type_annotation),
        _ => false,
    }
}

/// `SQLStatement`, or a union with it such as `SQLStatement | undefined`.
fn may_be_builder(ty: &TSType<'_>, types: &HashSet<String>) -> bool {
    match ty {
        TSType::TSUnionType(union) => union.types.iter().any(|ty| may_be_builder(ty, types)),
        _ => is_builder(ty, types),
    }
}

/// The type an inline object type gives `key`.
fn member_type<'b, 'a>(ty: &'b TSType<'a>, key: &str) -> Option<&'b TSType<'a>> {
    let TSType::TSTypeLiteral(literal) = ty else {
        return None;
    };
    literal.members.iter().find_map(|member| match member {
        TSSignature::TSPropertySignature(property)
            if static_key(&property.key).as_deref() == Some(key) =>
        {
            Some(&property.type_annotation.as_ref()?.type_annotation)
        }
        _ => None,
    })
}
