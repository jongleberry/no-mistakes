use sqlparser::ast::{SetExpr, Table};

pub(super) fn collect<'a>(body: &'a SetExpr, out: &mut Vec<&'a Table>) {
    match body {
        SetExpr::Table(table) => out.push(table),
        SetExpr::SetOperation { left, right, .. } => {
            collect(left, out);
            collect(right, out);
        }
        // Nested Query wrappers receive their own scoped visitor callbacks.
        _ => (),
    }
}
