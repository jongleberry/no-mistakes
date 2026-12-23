use sqlparser::ast::{Query, SetExpr, Statement};

/// The write a statement makes through its own body or its CTEs.
pub fn direct_write_kind(statement: &Statement) -> Option<&'static str> {
    match statement {
        Statement::Insert(_) => Some("INSERT"),
        Statement::Update(_) => Some("UPDATE"),
        Statement::Delete(_) => Some("DELETE"),
        Statement::Merge(_) => Some("MERGE"),
        Statement::CreateTable(create_table) if create_table.query.is_some() => {
            Some("CREATE TABLE AS")
        }
        Statement::Query(query) => query_write_kind(query),
        _ => None,
    }
}

fn query_write_kind(query: &Query) -> Option<&'static str> {
    set_expr_write_kind(query.body.as_ref()).or_else(|| {
        query.with.as_ref().and_then(|with| {
            with.cte_tables
                .iter()
                .find_map(|cte| query_write_kind(&cte.query))
        })
    })
}

fn set_expr_write_kind(expr: &SetExpr) -> Option<&'static str> {
    match expr {
        SetExpr::Insert(_) => Some("INSERT"),
        SetExpr::Update(_) => Some("UPDATE"),
        SetExpr::Delete(_) => Some("DELETE"),
        SetExpr::Merge(_) => Some("MERGE"),
        SetExpr::Select(select) if select.into.is_some() => Some("SELECT INTO"),
        _ => None,
    }
}
