use super::super::conditions::literal_condition;
use super::super::join::register_table_factor;
use super::super::query::query_produces_no_rows;
use super::super::scope::ScopeStack;
use super::super::{inspect_exprs, returning_exprs, LookupHistory};
use super::can_affect_rows;
use crate::statement_facts::SqlDuplicateKeyedLookupFact;
use sqlparser::ast::{
    Expr, Merge, MergeAction, MergeClauseKind, MergeInsertKind, MergeUpdateKind, OutputClause,
    TableFactor,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::statements::keyed_lookups) fn walk_merge(
    merge: &Merge,
    scopes: &mut ScopeStack,
    out: &mut Vec<SqlDuplicateKeyedLookupFact>,
) {
    scopes.push_frame();
    let mut base_seen = LookupHistory::new();
    register_table_factor(&merge.table, scopes, &mut base_seen, out);
    let target_ids = scopes.binding_ids(0..scopes.binding_count());
    register_table_factor(&merge.source, scopes, &mut base_seen, out);
    let source_ids = scopes.binding_ids(target_ids.len()..scopes.binding_count());
    let source_empty = matches!(&merge.source, TableFactor::Derived { subquery, .. }
        if query_produces_no_rows(subquery));
    if !source_empty {
        inspect_exprs(std::iter::once(&*merge.on), scopes, &mut base_seen, out);
    }
    let outer = scopes.snapshot();
    let mut category_seen = BTreeMap::new();
    let mut closed_categories = BTreeSet::new();
    if source_empty || !can_affect_rows(Some(&merge.on)) {
        closed_categories.insert(MergeClauseKind::Matched);
    }
    if source_empty {
        closed_categories.insert(MergeClauseKind::NotMatched);
    }
    let mut returning = Vec::new();
    for clause in &merge.clauses {
        let category = match clause.clause_kind {
            MergeClauseKind::NotMatchedByTarget => MergeClauseKind::NotMatched,
            kind => kind,
        };
        let predicate = clause.predicate.as_ref();
        if closed_categories.contains(&category) || !can_affect_rows(predicate) {
            continue;
        }
        let pred_seen = category_seen.entry(category).or_insert_with(|| {
            let mut seen = base_seen.clone();
            if category == MergeClauseKind::Matched {
                seen.restrict(&merge.on, &outer, true);
            } else if category == MergeClauseKind::NotMatchedBySource {
                seen.mark_null_bindings(&source_ids);
            }
            seen
        });
        if !pred_seen.is_reachable() {
            continue;
        }
        if let Some(predicate) = predicate {
            inspect_exprs(std::iter::once(predicate), scopes, pred_seen, out);
        }
        let mut action_seen = pred_seen.clone();
        if let Some(predicate) = predicate {
            action_seen.restrict(predicate, &outer, true);
            pred_seen.restrict(predicate, &outer, false);
        }
        if action_seen.is_reachable() {
            if merge.output.is_some() {
                if let Some(context) = Returning::new(&clause.action, &action_seen, &target_ids) {
                    returning.push(context);
                }
            }
            let mut exprs = Vec::new();
            collect_merge_action_exprs(&clause.action, &mut exprs);
            inspect_exprs(exprs, scopes, &mut action_seen, out);
        }
        if predicate.is_none() || predicate.and_then(literal_condition) == Some(true) {
            closed_categories.insert(category);
        }
    }
    if let Some(OutputClause::Returning { select_items, .. }) = &merge.output {
        inspect_returning(select_items, returning, scopes, out);
    }
    scopes.pop_frame();
}

enum Returning {
    Deleted(LookupHistory),
    Updated(LookupHistory),
    Inserted(LookupHistory),
}

impl Returning {
    fn new(action: &MergeAction, seen: &LookupHistory, target_ids: &[usize]) -> Option<Self> {
        match action {
            MergeAction::DoNothing { .. } => None,
            MergeAction::Delete { .. } => Some(Self::Deleted(seen.guard_only())),
            MergeAction::Update(_) => Some(Self::Updated(seen.without_bindings(target_ids))),
            MergeAction::Insert(_) => Some(Self::Inserted(seen.without_bindings(target_ids))),
        }
    }
}

fn inspect_returning(
    items: &[sqlparser::ast::SelectItem],
    contexts: Vec<Returning>,
    scopes: &mut ScopeStack,
    out: &mut Vec<SqlDuplicateKeyedLookupFact>,
) {
    let first_finding = out.len();
    let count = scopes.binding_count();
    let target = scopes.first_binding_id();
    for context in contexts {
        let (mut guards, absent) = match context {
            Returning::Deleted(guards) => {
                let [_, new] = scopes.add_returning_aliases(target, None);
                (guards, new)
            }
            Returning::Updated(guards) => {
                scopes.add_returning_aliases(None, target);
                (guards, None)
            }
            Returning::Inserted(guards) => {
                let [old, _] = scopes.add_returning_aliases(None, target);
                (guards, old)
            }
        };
        if let Some(absent) = absent {
            guards.mark_null_bindings(&[absent]);
        }
        let mut findings = Vec::new();
        inspect_exprs(
            returning_exprs(Some(items)),
            scopes,
            &mut guards,
            &mut findings,
        );
        scopes.truncate_bindings(count);
        for finding in findings {
            if !out[first_finding..].contains(&finding) {
                out.push(finding);
            }
        }
    }
}

fn collect_merge_action_exprs<'a>(action: &'a MergeAction, out: &mut Vec<&'a Expr>) {
    match action {
        MergeAction::Update(update) => {
            if let MergeUpdateKind::Set(assignments) = &update.kind {
                out.extend(assignments.iter().map(|a| &a.value));
            }
        }
        MergeAction::Insert(insert) => {
            if let MergeInsertKind::Values(values) = &insert.kind {
                for row in &values.rows {
                    out.extend(&row.content);
                }
            }
        }
        MergeAction::Delete { .. } | MergeAction::DoNothing { .. } => {}
    }
}
