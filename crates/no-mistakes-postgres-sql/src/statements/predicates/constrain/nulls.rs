use super::{hits, Cols, Ctx};
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, Value};

pub(super) fn test(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> Cols {
    let mut cols = Cols::default();
    cols.null_columns.extend(column(expr, ctx));
    cols
}

fn column(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> Option<(String, bool)> {
    if let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) {
        if let [schema, table, name] = parts.as_slice() {
            // A short qualifier is ambiguous when schemas share a table name.
            let source = &ctx.instances[ctx.index];
            let qualified = format!("{}.{}", ident_key(schema), ident_key(table));
            return (source.alias.is_none() && !ctx.alias_hidden && source.table == qualified)
                .then(|| (ident_key(name), true));
        }
    }
    hits::column_hit(expr, ctx).and_then(hits::null_column)
}

pub(super) fn literal(value: &Value) -> Cols {
    Cols {
        never_true: matches!(value, Value::Boolean(false) | Value::Null),
        ..Cols::default()
    }
}
