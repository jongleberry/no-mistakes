//! Each referenced CTE must satisfy its own bound. Walk definitions backwards so a
//! diamond of references checks the shared input once and never expands a query tree.
use super::{collect_from, collect_pins, select_pins, SqlPinnedRelation, SqlPinnedSource};
use crate::conflict::{
    single_row::{limits_to_one_row, query_is_potentially_multi_row},
    SqlInsertSourceShape,
};
use crate::idents::{ident_key, relation_part_key};
use sqlparser::ast::{
    Expr, FromTable, Query, SetExpr, Statement, TableWithJoins, UpdateTableFromKind, With,
};
use std::collections::BTreeSet;

mod exclusive;

pub(in crate::conflict) fn prove(
    source: &Query,
    with: &With,
    binds: &[(u32, u32)],
    fact: &mut SqlInsertSourceShape,
) {
    if with.recursive || !fact.multi_row || expands(source) {
        return;
    }
    let mut scope = Scope {
        names: with
            .cte_tables
            .iter()
            .map(|cte| relation_part_key(&ident_key(&cte.alias.name)))
            .collect(),
        needed: BTreeSet::new(),
        groups: Vec::new(),
        binds,
    };
    if scope.collect(source, with).is_some() {
        fact.cte_sources = scope.groups;
    }
}

struct Scope<'a> {
    names: BTreeSet<String>,
    needed: BTreeSet<String>,
    groups: Vec<SqlPinnedSource>,
    binds: &'a [(u32, u32)],
}

impl Scope<'_> {
    fn collect(&mut self, source: &Query, with: &With) -> Option<()> {
        let SetExpr::Select(select) = source.body.as_ref() else {
            return None;
        };
        self.read(select_pins(select, self.binds)?)?;
        if self.needed.is_empty() {
            return None;
        }
        for cte in with.cte_tables.iter().rev() {
            let name = relation_part_key(&ident_key(&cte.alias.name));
            if self.needed.remove(&name) {
                self.definition(&cte.query, with)?;
            }
        }
        self.needed.is_empty().then_some(())
    }

    fn read(&mut self, mut group: SqlPinnedSource) -> Option<()> {
        for relation in &mut group.relations {
            if self.names.contains(&relation.identity) {
                relation.bounded_cte = true;
                self.needed.insert(relation.identity.clone());
            }
        }
        self.groups.push(group);
        Some(())
    }

    fn definition(&mut self, query: &Query, with: &With) -> Option<()> {
        if query.with.is_some() {
            return None;
        }
        if limits_to_one_row(query) {
            return Some(());
        }
        if expands(query) {
            return None;
        }
        if !query_is_potentially_multi_row(query, self.binds) {
            return Some(());
        }
        match query.body.as_ref() {
            SetExpr::Select(select) => self.read(select_pins(select, self.binds)?),
            SetExpr::Insert(Statement::Insert(insert)) if insert.returning.is_some() => {
                self.definition(insert.source.as_deref()?, with)
            }
            SetExpr::Update(Statement::Update(update)) if update.returning.is_some() => {
                let extra = match &update.from {
                    Some(UpdateTableFromKind::AfterSet(tables)) => tables.as_slice(),
                    Some(_) => return None,
                    None => &[],
                };
                self.target(&update.table, extra, update.selection.as_ref()?)
            }
            SetExpr::Delete(Statement::Delete(delete)) if delete.returning.is_some() => {
                let FromTable::WithFromKeyword(tables) = &delete.from else {
                    return None;
                };
                let [target] = tables.as_slice() else {
                    return None;
                };
                self.target(
                    target,
                    delete.using.as_deref().unwrap_or_default(),
                    delete.selection.as_ref()?,
                )
            }
            SetExpr::SetOperation { .. } => {
                let (input, update) = exclusive::branches(query, with)?;
                self.needed.extend([input, update]);
                Some(())
            }
            _ => None,
        }
    }

    // PostgreSQL modifies each target once. Extra relations matter for resolving
    // columns, but need no key proof and cannot supply a constant target value.
    fn target(
        &mut self,
        target: &TableWithJoins,
        extra: &[TableWithJoins],
        selection: &Expr,
    ) -> Option<()> {
        let mut specs = Vec::new();
        for table in std::iter::once(target).chain(extra) {
            collect_from(table, &mut specs, &mut Vec::new())?;
        }
        let mut relations: Vec<_> = specs.iter().map(SqlPinnedRelation::from).collect();
        collect_pins(
            selection,
            &specs,
            self.binds,
            &mut relations,
            &mut Vec::new(),
        );
        relations.truncate(1);
        self.groups.push(SqlPinnedSource {
            relations,
            join_equalities: Vec::new(),
        });
        Some(())
    }
}

// Set-returning expressions can also expand rows outside the select list.
// A literal row cap applies after expansion.
fn expands(query: &Query) -> bool {
    use sqlparser::ast::{Distinct, GroupByExpr};
    let SetExpr::Select(select) = query.body.as_ref() else {
        return matches!(query.body.as_ref(), SetExpr::Query(_));
    };
    query.order_by.is_some()
        || matches!(select.distinct, Some(Distinct::On(_)))
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
}
