use super::{hits, Cols, Ctx};
use crate::idents::{ident_key, unwrap_expr};
use crate::SqlNullColumn;
use sqlparser::ast::{Expr, Value};

pub(super) fn test(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> Cols {
    let mut cols = Cols::default();
    cols.null_columns.extend(column(expr, ctx));
    cols
}

fn column(
    expr: &Expr,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> Option<(SqlNullColumn, bool)> {
    let scoped = |name, join_peers| SqlNullColumn {
        name,
        before_join_alias: !ctx.top_selection
            && !ctx.join_has_column_aliases
            && ctx.instances[ctx.index].outer_join_column_aliases.is_some(),
        join_peers,
    };
    if let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) {
        if let [schema, table, name] = parts.as_slice() {
            // A short qualifier is ambiguous when schemas share a table name.
            let source = &ctx.instances[ctx.index];
            let qualified = format!("{}.{}", ident_key(schema), ident_key(table));
            return (source.alias.is_none() && !ctx.alias_hidden && source.table == qualified)
                .then(|| (scoped(ident_key(name), None), true));
        }
    }
    let hit = hits::column_hit(expr, ctx)?;
    hit.all_base
        .then(|| (scoped(hit.column, hit.join_peers), hit.proven))
}

pub(super) fn literal(value: &Value) -> Cols {
    Cols {
        never_true: matches!(value, Value::Boolean(false) | Value::Null),
        ..Cols::default()
    }
}
