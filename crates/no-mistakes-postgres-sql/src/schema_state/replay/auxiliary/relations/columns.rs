use super::RelationKey;
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::schema_state::regclass::{self, Reference};
use crate::schema_state::replay::alter::expressions;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelation, SchemaState, SchemaTrigger,
};
use sqlparser::ast::{Expr, ObjectName, Query, TriggerEvent, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(in crate::schema_state::replay) fn drop_column_dependents(
    state: &mut SchemaState,
    dropped: &BTreeMap<RelationKey, BTreeSet<String>>,
    at: &SchemaProvenance,
) {
    for (key, removed) in dropped {
        let Some(rel) = state.relations.get_mut(key) else {
            continue;
        };
        rel.triggers
            .retain(|_, trigger| !trigger_depends_on(trigger, removed));
        let mut uncertain = false;
        rel.policies.retain(|_, policy| {
            let mut drop = false;
            for expr in policy.using_ast.iter().chain(&policy.check_ast) {
                if has_query(expr) {
                    uncertain = true;
                } else {
                    drop |= removed
                        .iter()
                        .any(|column| expressions::references(expr, column));
                }
            }
            !drop
        });
        if uncertain {
            rel.coverage
                .mark_unknown(Cat::Rls, "policy query may depend on a dropped column", at);
        }
    }
    invalidate_policy_relation_references(state, dropped.keys(), at);
}

pub(in crate::schema_state::replay) fn invalidate_policy_relation_references<'a>(
    state: &mut SchemaState,
    changed: impl IntoIterator<Item = &'a RelationKey>,
    at: &SchemaProvenance,
) {
    let changed: BTreeSet<_> = changed.into_iter().collect();
    if changed.is_empty() {
        return;
    }
    for rel in state.relations.values_mut() {
        let references_changed_relation = rel.policies.values().any(|policy| {
            policy
                .using_ast
                .iter()
                .chain(&policy.check_ast)
                .any(|expr| expr.visit_erased(&mut PolicyRelations(&changed)).is_break())
        });
        if references_changed_relation {
            rel.coverage.mark_unknown(
                Cat::Rls,
                "policy query may depend on a changed relation",
                at,
            );
        }
    }
}

struct PolicyRelations<'a>(&'a BTreeSet<&'a RelationKey>);

impl Visitor for PolicyRelations<'_> {
    type Break = ();

    fn pre_visit_relation(&mut self, name: &ObjectName) -> ControlFlow<()> {
        let mut parts = name
            .0
            .iter()
            .rev()
            .filter_map(|part| part.as_ident())
            .map(ident_key);
        let table = parts.next();
        let schema = parts.next();
        if table
            .as_deref()
            .is_some_and(|table| self.matches(schema.as_deref(), table))
        {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn pre_visit_expr(&mut self, expression: &Expr) -> ControlFlow<()> {
        let affected = match regclass::reference(expression) {
            Some(Reference::Name(name)) => self.matches(name.schema.as_deref(), &name.name),
            Some(Reference::UnresolvedLiteral) => true,
            None => false,
        };
        if affected {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

impl PolicyRelations<'_> {
    fn matches(&self, schema: Option<&str>, table: &str) -> bool {
        self.0
            .iter()
            .any(|key| table == key.1 && schema.is_none_or(|schema| schema == key.0))
    }
}

fn trigger_depends_on(trigger: &SchemaTrigger, removed: &BTreeSet<String>) -> bool {
    trigger.ast.events.iter().any(|event| {
        matches!(event, TriggerEvent::Update(columns) if columns.iter().any(|column| removed.contains(&ident_key(column))))
    }) || trigger.ast.condition.as_ref().is_some_and(|expr| {
        removed.iter().any(|column| expressions::references(expr, column))
    })
}

pub(in crate::schema_state::replay) fn rename_local_column(
    rel: &mut SchemaRelation,
    old: &str,
    new: &str,
    at: &SchemaProvenance,
) {
    for trigger in rel.triggers.values_mut() {
        for event in &mut trigger.ast.events {
            if let TriggerEvent::Update(columns) = event {
                for column in columns.iter_mut().filter(|column| ident_key(column) == old) {
                    *column = expressions::pg_ident(new);
                }
            }
        }
        if let Some(condition) = &mut trigger.ast.condition {
            expressions::rename(condition, old, new);
        }
        trigger.definition = trigger.ast.to_string();
    }
    for policy in rel.policies.values_mut() {
        for (expr, text) in [
            (&mut policy.using_ast, &mut policy.using),
            (&mut policy.check_ast, &mut policy.with_check),
        ] {
            if let Some(expr) = expr {
                if has_query(expr) {
                    rel.coverage.mark_unknown(
                        Cat::Rls,
                        "policy query may depend on a renamed column",
                        at,
                    );
                } else {
                    expressions::rename(expr, old, new);
                    *text = Some(expr.to_string());
                }
            }
        }
    }
}

pub(in crate::schema_state::replay) fn has_query(expr: &Expr) -> bool {
    struct FindQuery;
    impl Visitor for FindQuery {
        type Break = ();
        fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            ControlFlow::Break(())
        }
    }
    expr.visit_erased(&mut FindQuery).is_break()
}
