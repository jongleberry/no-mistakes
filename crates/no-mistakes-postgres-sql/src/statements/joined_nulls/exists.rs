use super::{base_table, column, equality, Key, Op};
use crate::idents::{ident_key, stored_identifier, unwrap_expr};
use sqlparser::ast::{
    Expr, GroupByExpr, ObjectName, Query, SelectItem, SetExpr, Spanned, TableAlias, TableFactor,
};

// An aggregate without grouping can return a row on empty input.
pub(in crate::statements) fn matching_row<'a>(
    query: &'a Query,
    outer: &str,
) -> Option<(&'a ObjectName, &'a TableAlias, &'a Expr)> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [source] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::Table {
        name,
        alias: Some(local),
        args: None,
        ..
    } = &source.relation
    else {
        return None;
    };
    if stored_identifier(&ident_key(&local.name)) == stored_identifier(outer)
        || !source.joins.is_empty()
        || !matches!(
            select.projection.as_slice(),
            [SelectItem::UnnamedExpr(Expr::Value(_))]
        )
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
        || select.having.is_some()
        || !select.named_window.is_empty()
        || query.order_by.is_some()
        || select.distinct.is_some()
    {
        return None;
    }
    Some((name, local, select.selection.as_ref()?))
}

impl Key<'_> {
    // With no catalog, distinguish a lookup on another foreign key from
    // an unguarded alternative or a lookup of a different row of this table.
    pub(super) fn other_lookup(&self, query: &Query) -> bool {
        let SetExpr::Select(select) = query.body.as_ref() else {
            return false;
        };
        let ([from], Some(filter)) = (select.from.as_slice(), &select.selection) else {
            return false;
        };
        let Some((name, local)) = super::table(&from.relation, self.ctes) else {
            return false;
        };
        query.with.is_none()
            && name != self.target
            && local != self.outer
            && parts(filter, Op::And).iter().any(|expr| {
                equality(expr, &local, self.outer).is_some_and(|(_, key)| key != self.foreign)
            })
    }

    pub(super) fn nulls(&self, query: &Query, positions: &mut Vec<(usize, usize)>) -> Vec<String> {
        let Some((name, alias, predicate)) = matching_row(query, self.outer) else {
            return vec![];
        };
        if query.with.is_some()
            || !alias.columns.is_empty()
            || base_table(name, self.ctes).as_deref() != Some(self.target)
            || crate::idents::catalog_object_name(name).as_deref() != Some(self.target)
        {
            return vec![];
        }
        let local = ident_key(&alias.name);
        let terms = parts(predicate, Op::And);
        let through_join = stored_identifier(&local) != stored_identifier(self.alias)
            && terms.iter().any(|term| {
                equality(term, &local, self.alias)
                    .is_some_and(|(a, b)| a == self.joined && b == self.joined)
            });
        if !through_join
            && !terms.iter().any(|term| {
                equality(term, &local, self.outer)
                    .is_some_and(|(a, b)| a == self.joined && b == self.foreign)
            })
        {
            return vec![];
        }
        let nulls: Vec<_> = terms
            .into_iter()
            .filter_map(|term| match term {
                Expr::IsNull(value) => column(value, &local),
                _ => None,
            })
            .collect();
        if !nulls.is_empty() && (through_join || self.share_source) {
            let start = query.body.span().start;
            positions.push((start.line as usize, start.column as usize));
        }
        nulls
    }
}

pub(super) fn parts(expr: &Expr, op: Op) -> Vec<&Expr> {
    fn collect<'a>(expr: &'a Expr, op: &Op, out: &mut Vec<&'a Expr>) {
        let expr = unwrap_expr(expr);
        if let Expr::BinaryOp {
            left,
            op: found,
            right,
        } = expr
        {
            if found == op {
                collect(left, op, out);
                collect(right, op, out);
                return;
            }
        }
        out.push(expr);
    }
    let mut result = Vec::new();
    collect(expr, &op, &mut result);
    result
}
