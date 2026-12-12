use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    implicit_output_label,
};
use sqlparser::ast::{Expr, Select, SelectItem};

pub(super) struct OutputColumn {
    pub(super) name: String,
    pub(super) direct_source_column: Option<String>,
}

pub(super) fn collect(select: &Select) -> Vec<OutputColumn> {
    select.projection.iter().filter_map(output_column).collect()
}

fn output_column(item: &SelectItem) -> Option<OutputColumn> {
    match item {
        SelectItem::ExprWithAlias { expr, alias } => Some(OutputColumn {
            name: ident_key(alias),
            direct_source_column: direct_source_column(expr),
        }),
        SelectItem::UnnamedExpr(expr) => Some(OutputColumn {
            name: implicit_output_label(expr)?,
            direct_source_column: direct_source_column(expr),
        }),
        _ => None,
    }
}

fn direct_source_column(expr: &Expr) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(column) if column.quote_style.is_some() => Some(ident_key(column)),
        Expr::CompoundIdentifier(parts) if parts.len() == 2 || parts.len() == 3 => {
            parts.last().map(ident_key)
        }
        _ => None,
    }
}

pub(super) fn shadows(outputs: &[OutputColumn], column: &str) -> bool {
    outputs
        .iter()
        .find(|output| output.name == column)
        .is_some_and(|output| output.direct_source_column.as_deref() != Some(column))
}
