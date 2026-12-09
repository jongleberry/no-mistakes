use no_mistakes_postgres_sql::{idents::ident_key, SchemaState};
use sqlparser::ast::{DataType, Expr, Value};

type EnumType = (String, String);

pub(super) fn enum_literal_cast(
    expr: &Expr,
    schema: &str,
    state: &SchemaState,
) -> Option<EnumType> {
    let Expr::Cast {
        expr: inner,
        data_type: DataType::Custom(name, _),
        ..
    } = expr
    else {
        return None;
    };
    if !matches!(
        inner.as_ref(),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    ) {
        return None;
    }
    let parts = name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect::<Vec<_>>();
    let target = match parts.as_slice() {
        [name] => (schema.to_string(), name.clone()),
        [schema, name] => (schema.clone(), name.clone()),
        _ => return None,
    };
    state.enums.contains_key(&target).then_some(target)
}

pub(super) fn remove_cast(expr: &mut Expr) {
    let original = std::mem::replace(expr, Expr::Value(Value::Null.with_empty_span()));
    if let Expr::Cast { expr: inner, .. } = original {
        *expr = *inner;
    }
}
