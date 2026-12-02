use super::super::super::table::lookup_table;
use crate::erased_visit_mut::VisitMutErased;
use crate::idents::{
    ident_key, implicit_output_label, object_name_identity, relation_suffix_name, unwrap_expr,
};
use sqlparser::ast::{Expr, GroupByExpr, OrderByExpr, Query, Select, SelectItem, VisitorMut};
use std::ops::ControlFlow;

pub(super) fn normalize_local_columns(select: &mut Select, order: &mut [OrderByExpr]) {
    let [table] = select.from.as_slice() else {
        return;
    };
    if !table.joins.is_empty() {
        return;
    }
    let Some((name, alias)) = lookup_table(&table.relation) else {
        return;
    };
    let qualifier = alias.map_or_else(
        || relation_suffix_name(&object_name_identity(name)),
        |alias| ident_key(&alias.name),
    );

    struct LocalColumns<'a> {
        qualifier: &'a str,
        depth: usize,
    }

    impl VisitorMut for LocalColumns<'_> {
        type Break = ();

        fn pre_visit_query(&mut self, _: &mut Query) -> ControlFlow<()> {
            self.depth += 1;
            ControlFlow::Continue(())
        }

        fn post_visit_query(&mut self, _: &mut Query) -> ControlFlow<()> {
            self.depth -= 1;
            ControlFlow::Continue(())
        }

        fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
            if self.depth == 0 {
                if let Expr::CompoundIdentifier(parts) = expr {
                    if let [qualifier, column] = parts.as_slice() {
                        if ident_key(qualifier) == self.qualifier {
                            *expr = Expr::Identifier(column.clone());
                        }
                    }
                }
            }
            ControlFlow::Continue(())
        }
    }

    let mut unknown_output_name = false;
    let different_output_names: crate::fx::FxHashSet<_> = select
        .projection
        .iter()
        .filter_map(|item| {
            let name = match item {
                SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
                SelectItem::UnnamedExpr(expr) => match unwrap_expr(expr) {
                    Expr::Identifier(_) | Expr::CompoundIdentifier(_) => return None,
                    other => implicit_output_label(other),
                },
                _ => None,
            };
            unknown_output_name |= name.is_none();
            name
        })
        .collect();
    let mut visitor = LocalColumns {
        qualifier: &qualifier,
        depth: 0,
    };
    for expr in select
        .projection
        .iter_mut()
        .filter_map(|item| match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => Some(expr),
            _ => None,
        })
        .chain(select.selection.iter_mut())
    {
        let _ = expr.visit_mut_erased(&mut visitor);
    }
    if let GroupByExpr::Expressions(keys, _) = &mut select.group_by {
        let _ = keys.visit_mut_erased(&mut visitor);
    }
    for OrderByExpr { expr, .. } in order {
        if matches!(unwrap_expr(expr), Expr::CompoundIdentifier(parts)
            if unknown_output_name || parts.last().is_some_and(|name| different_output_names.contains(&ident_key(name))))
        {
            continue;
        }
        let _ = expr.visit_mut_erased(&mut visitor);
    }
}
