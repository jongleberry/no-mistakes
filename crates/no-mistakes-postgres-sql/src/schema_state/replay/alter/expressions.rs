use super::RelationKey;
use crate::erased_visit::VisitErased;
use crate::erased_visit_mut::VisitMutErased;
use crate::idents::{ident_key, pg_quote_ident};
use crate::schema_state::SchemaIndex;
use sqlparser::ast::{Expr, Ident, ObjectName, Visitor, VisitorMut};
use std::ops::ControlFlow;

pub(in crate::schema_state::replay) fn references(expression: &Expr, column: &str) -> bool {
    struct Find<'a>(&'a str);
    impl Visitor for Find<'_> {
        type Break = ();

        fn pre_visit_expr(&mut self, expression: &Expr) -> ControlFlow<Self::Break> {
            if column_ident(expression).is_some_and(|ident| ident_key(ident) == self.0) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }
    }
    expression.visit_erased(&mut Find(column)).is_break()
}

pub(in crate::schema_state::replay) fn rename(expression: &mut Expr, old: &str, new: &str) {
    struct Rename<'a>(&'a str, &'a str);
    impl VisitorMut for Rename<'_> {
        type Break = ();

        fn pre_visit_expr(&mut self, expression: &mut Expr) -> ControlFlow<Self::Break> {
            let ident = match expression {
                Expr::Identifier(ident) => Some(ident),
                Expr::CompoundIdentifier(parts) => parts.last_mut(),
                _ => None,
            };
            if let Some(ident) = ident.filter(|ident| ident_key(ident) == self.0) {
                *ident = pg_ident(self.1);
            }
            ControlFlow::Continue(())
        }
    }
    let _ = expression.visit_mut_erased(&mut Rename(old, new));
}

fn column_ident(expression: &Expr) -> Option<&Ident> {
    match expression {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    }
}

pub(super) fn rename_index_column(
    index: &mut SchemaIndex,
    owner: &RelationKey,
    old: &str,
    new: &str,
) {
    for key in &mut index.keys {
        if key.column.as_deref() == Some(old) {
            key.column = Some(new.to_string());
            key.expression = pg_quote_ident(new);
        }
    }
    for column in &mut index.include_columns {
        if column == old {
            *column = new.to_string();
        }
    }
    if let Some(ast) = index.ast.as_mut() {
        for (column, key) in ast.columns.iter_mut().zip(&mut index.keys) {
            rename(&mut column.column.expr, old, new);
            key.expression = column.column.expr.to_string();
        }
        for name in &mut ast.include {
            if ident_key(name) == old {
                *name = pg_ident(new);
            }
        }
        if let Some(predicate) = &mut ast.predicate {
            rename(predicate, old, new);
            index.predicate = Some(predicate.to_string());
        }
    }
    render_index(index, owner);
}

pub(super) fn render_index(index: &mut SchemaIndex, owner: &RelationKey) {
    index.definition = if let Some(ast) = index.ast.as_mut() {
        ast.name = Some(ObjectName::from(vec![pg_ident(&index.name)]));
        ast.table_name = ObjectName::from(vec![pg_ident(&owner.0), pg_ident(&owner.1)]);
        ast.to_string()
    } else {
        let keys = index
            .keys
            .iter()
            .map(|key| key.expression.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let mut definition = format!(
            "CREATE UNIQUE INDEX {} ON {}.{} USING btree ({keys})",
            pg_quote_ident(&index.name),
            pg_quote_ident(&owner.0),
            pg_quote_ident(&owner.1)
        );
        if !index.include_columns.is_empty() {
            let columns = index
                .include_columns
                .iter()
                .map(|name| pg_quote_ident(name))
                .collect::<Vec<_>>()
                .join(", ");
            definition.push_str(&format!(" INCLUDE ({columns})"));
        }
        definition
    };
}

pub(in crate::schema_state::replay) fn pg_ident(name: &str) -> Ident {
    if pg_quote_ident(name).starts_with('"') {
        Ident::with_quote('"', name)
    } else {
        Ident::new(name)
    }
}
