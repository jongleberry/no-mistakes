use super::{
    unwrap_ts_wrappers, Arm, Expression, Node, ObjectPropertyKind, PropertyKey, ScopeVisitor,
    TSLiteral, TSType, TSTypeQueryExprName, MAX_EMBEDDED_SQL_VARIANTS,
};
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_syntax::number::ToJsString;

fn index(value: f64) -> Option<Node> {
    Some(Node::Index(value.to_js_string().parse().ok()?))
}

pub(super) fn literal_index(expr: &Expression<'_>) -> Option<Arm> {
    let Expression::NumericLiteral(value) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    Some(Arm {
        node: index(value.value)?,
        choices: Vec::new(),
        root: None,
        provenance: None,
        type_annotation: false,
    })
}

pub(super) fn parameter_indices(ty: &TSType<'_>, depth: u8) -> Option<Vec<Node>> {
    let depth = depth.checked_sub(1)?;
    match ty {
        TSType::TSParenthesizedType(inner) => parameter_indices(&inner.type_annotation, depth),
        TSType::TSLiteralType(literal) => {
            let TSLiteral::NumericLiteral(value) = &literal.literal else {
                return None;
            };
            Some(vec![index(value.value)?])
        }
        TSType::TSUnionType(union) => {
            let mut values = Vec::new();
            for member in &union.types {
                values.extend(parameter_indices(member, depth)?);
                if values.len() > MAX_EMBEDDED_SQL_VARIANTS {
                    return None;
                }
            }
            Some(values)
        }
        _ => None,
    }
}

pub(super) fn record_keys(init: &Expression<'_>) -> Option<Vec<String>> {
    let (Expression::ObjectExpression(object), _) = super::relation::unwrap_const_preserving(init)
    else {
        return None;
    };
    if object.properties.is_empty() || object.properties.len() > MAX_EMBEDDED_SQL_VARIANTS {
        return None;
    }
    object
        .properties
        .iter()
        .map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            if !matches!(
                property.key,
                PropertyKey::StaticIdentifier(_) | PropertyKey::StringLiteral(_)
            ) || property.key.is_computed()
            {
                return None;
            }
            let key = static_property_key_name(&property.key)?;
            (key != "__proto__").then(|| key.into_owned())
        })
        .collect()
}

pub(super) fn keyof_record(visitor: &ScopeVisitor<'_>, mut ty: &TSType<'_>) -> Option<Vec<String>> {
    while let TSType::TSParenthesizedType(inner) = ty {
        ty = &inner.type_annotation;
    }
    let TSType::TSTypeQuery(query) = ty else {
        return None;
    };
    let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name else {
        return None;
    };
    let scope = visitor
        .scopes
        .iter()
        .rposition(|scope| scope.contains_key(name.name.as_str()))?;
    visitor.literal_objects.closed.const_record_keys[scope]
        .get(name.name.as_str())
        .cloned()
}
