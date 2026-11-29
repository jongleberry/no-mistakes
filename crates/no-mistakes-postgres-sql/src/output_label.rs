use sqlparser::ast::{Query, SelectItem, SetExpr};

pub(super) fn scalar_subquery(query: &Query) -> Option<(String, bool)> {
    let mut body = query.body.as_ref();
    loop {
        match body {
            SetExpr::Query(query) => body = query.body.as_ref(),
            SetExpr::SetOperation { left, .. } => body = left,
            _ => break,
        }
    }
    match body.as_select()?.projection.as_slice() {
        [SelectItem::ExprWithAlias { alias, .. }] => Some((super::idents::ident_key(alias), true)),
        [SelectItem::UnnamedExpr(expr)] => {
            super::idents::output_label(expr).map(|(name, _)| (name, true))
        }
        _ => None,
    }
}
