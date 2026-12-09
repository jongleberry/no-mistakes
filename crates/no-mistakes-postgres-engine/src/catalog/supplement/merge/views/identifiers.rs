use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Expr, Ident, SelectItem};

pub(super) fn normalize_select_item(item: SelectItem) -> SelectItem {
    match item {
        SelectItem::ExprWithAlias { expr, alias } if redundant_alias(&expr, &alias) => {
            SelectItem::UnnamedExpr(expr)
        }
        item => item,
    }
}

fn redundant_alias(expr: &Expr, alias: &Ident) -> bool {
    let column = match expr {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    };
    column.is_some_and(|column| ident_key(column) == ident_key(alias))
}

pub(super) fn normalize_ident(ident: &mut Ident) {
    if ident.quote_style.is_none() {
        ident.value.make_ascii_lowercase();
        ident.quote_style = Some('"');
    }
}
