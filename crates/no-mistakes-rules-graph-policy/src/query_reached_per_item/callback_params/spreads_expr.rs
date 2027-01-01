use no_mistakes_core::codebase::dependencies::extract::ValueExpression;

pub(super) fn expr_references(
    expr: &ValueExpression,
    scope: usize,
    name: &str,
    allow_length: bool,
) -> bool {
    match expr {
        ValueExpression::Named {
            name: n,
            scope: Some(s),
            ..
        } => *s == scope && n == name,
        ValueExpression::Member(inner, prop) if allow_length && prop == "length" => {
            !matches!(
                inner.as_ref(),
                ValueExpression::Named { name: n, scope: Some(s), .. } if *s == scope && n == name
            ) && expr_references(inner, scope, name, false)
        }
        ValueExpression::Derived(parts) => parts
            .iter()
            .any(|p| expr_references(p, scope, name, allow_length)),
        ValueExpression::Awaited(inner)
        | ValueExpression::Member(inner, _)
        | ValueExpression::OpaqueMember(inner) => expr_references(inner, scope, name, false),
        ValueExpression::Either(l, r)
        | ValueExpression::Nullish(l, r)
        | ValueExpression::Default(l, r)
        | ValueExpression::ShortCircuit(_, l, r) => {
            expr_references(l, scope, name, false) || expr_references(r, scope, name, false)
        }
        ValueExpression::Object(fields, _) | ValueExpression::Array(fields) => fields
            .values()
            .any(|v| expr_references(v, scope, name, false)),
        ValueExpression::OpenObject(fields, spreads, dynamic) => {
            fields
                .values()
                .any(|v| expr_references(v, scope, name, false))
                || spreads
                    .iter()
                    .any(|v| expr_references(v, scope, name, false))
                || dynamic
                    .iter()
                    .any(|v| expr_references(v, scope, name, false))
        }
        _ => false,
    }
}
