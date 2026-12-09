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
    } else if redundant_quotes(&ident.value) {
        ident.quote_style = None;
    }
}

fn redundant_quotes(value: &str) -> bool {
    let mut chars = value.chars();
    let valid_start = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_');
    valid_start
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$')
        && unquoted_identifier_is_stable(value)
}

fn unquoted_identifier_is_stable(value: &str) -> bool {
    let Ok(statements) = crate::parse_postgres_sql(&format!("SELECT {value}")) else {
        return false;
    };
    let mut statements = statements.into_iter();
    let Some(sqlparser::ast::Statement::Query(query)) = statements.next() else {
        return false;
    };
    if statements.next().is_some() {
        return false;
    }
    let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
        return false;
    };
    matches!(
        select.projection.as_slice(),
        [SelectItem::UnnamedExpr(Expr::Identifier(ident))] if ident.quote_style.is_none()
    )
}
