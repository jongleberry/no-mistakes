mod claims;
mod conditions;
mod conflict;
mod factor;
mod merge;
mod query;
mod returning;
mod side_queries;
use super::{SqlRelationPredicateFact, SqlSelectFact};
use factor::walk_factor;
use returning::walk_returning;
use side_queries::{delete_tables, from_tables, push_group, walk_side_queries};
use sqlparser::ast::Statement;

type PlaceholderPositions<'a> = super::value::PlaceholderPositions<'a>;

struct Collector<'sql, 'positions, 'out, 'ast> {
    sql: &'sql str,
    /// `WITH` items visible to the statement being walked, outermost first.
    with_items: Vec<&'ast sqlparser::ast::Cte>,
    updates: &'out mut Vec<Vec<SqlRelationPredicateFact>>,
    deletes: &'out mut Vec<Vec<SqlRelationPredicateFact>>,
    selects: &'out mut Vec<SqlSelectFact>,
    column_uses: &'out mut Vec<super::SqlColumnUseFact>,
    positions: PlaceholderPositions<'positions>,
}

pub(super) fn collect(
    sql: &str,
    statement: &Statement,
    updates: &mut Vec<Vec<SqlRelationPredicateFact>>,
    deletes: &mut Vec<Vec<SqlRelationPredicateFact>>,
    selects: &mut Vec<SqlSelectFact>,
    column_uses: &mut Vec<super::SqlColumnUseFact>,
    positions: PlaceholderPositions<'_>,
) {
    Collector {
        sql,
        with_items: Vec::new(),
        updates,
        deletes,
        selects,
        column_uses,
        positions,
    }
    .collect_in_scope(statement, &[]);
}

impl<'ast> Collector<'_, '_, '_, 'ast> {
    pub(super) fn collect_in_scope(&mut self, statement: &'ast Statement, ctes: &[String]) {
        match statement {
            Statement::Update(update) => {
                let from = update.from.as_ref().map(from_tables).unwrap_or(&[]);
                let mut tables = vec![update.table.clone()];
                tables.extend(from.iter().cloned());
                let mutation_scope = super::select::StarScope::mutation(&tables, ctes);
                let outer = super::select::StarScope::with_outer(mutation_scope, &[]);
                self.column_uses.extend(super::select::mutation_column_uses(
                    &tables,
                    update.selection.as_ref(),
                    ctes,
                    self.positions,
                ));
                push_group(
                    self.sql,
                    &tables,
                    update.selection.as_ref(),
                    ctes,
                    &self.with_items,
                    self.positions,
                    self.updates,
                );
                walk_side_queries(
                    self.sql,
                    (from, &update.table.joins),
                    update.selection.as_ref(),
                    ctes,
                    &outer,
                    self.selects,
                    self.positions,
                );
                for assignment in &update.assignments {
                    super::select::walk_expr_with_outer(
                        self.sql,
                        &assignment.value,
                        ctes,
                        false,
                        &outer,
                        self.positions,
                        self.selects,
                    );
                }
                walk_returning(
                    self.sql,
                    update.returning.as_deref(),
                    ctes,
                    &outer,
                    self.positions,
                    self.selects,
                );
            }
            Statement::Delete(delete) => {
                let target_tables = delete_tables(&delete.from);
                let target_joins = target_tables
                    .first()
                    .map(|t| t.joins.clone())
                    .unwrap_or_default();
                let using = delete.using.as_deref().unwrap_or(&[]);
                let mut tables = target_tables;
                tables.extend(using.iter().cloned());
                let mutation_scope = super::select::StarScope::mutation(&tables, ctes);
                let outer = super::select::StarScope::with_outer(mutation_scope, &[]);
                self.column_uses.extend(super::select::mutation_column_uses(
                    &tables,
                    delete.selection.as_ref(),
                    ctes,
                    self.positions,
                ));
                push_group(
                    self.sql,
                    &tables,
                    delete.selection.as_ref(),
                    ctes,
                    &self.with_items,
                    self.positions,
                    self.deletes,
                );
                walk_side_queries(
                    self.sql,
                    (using, &target_joins),
                    delete.selection.as_ref(),
                    ctes,
                    &outer,
                    self.selects,
                    self.positions,
                );
                walk_returning(
                    self.sql,
                    delete.returning.as_deref(),
                    ctes,
                    &outer,
                    self.positions,
                    self.selects,
                );
            }
            Statement::Query(query) => self.collect_query(query, ctes),
            Statement::Insert(insert) => {
                if let Some(source) = insert.source.as_deref() {
                    self.collect_query(source, ctes);
                }
                let (target_outer, conflict_outer) = insert_scopes(insert);
                conflict::collect(
                    self.sql,
                    insert.on.as_ref(),
                    ctes,
                    &conflict_outer,
                    self.selects,
                    self.positions,
                );
                walk_returning(
                    self.sql,
                    insert.returning.as_deref(),
                    ctes,
                    &target_outer,
                    self.positions,
                    self.selects,
                );
            }
            Statement::Merge(statement) => {
                merge::collect(self.sql, statement, ctes, self.selects, self.positions);
            }
            _ => {}
        }
    }
}

fn insert_scopes(
    insert: &sqlparser::ast::Insert,
) -> (Vec<super::select::StarScope>, Vec<super::select::StarScope>) {
    let sqlparser::ast::TableObject::TableName(name) = &insert.table else {
        return (Vec::new(), Vec::new());
    };
    let table = crate::idents::object_name_identity(name);
    let alias = insert
        .table_alias
        .as_ref()
        .map(|a| crate::idents::relation_part_key(&crate::idents::ident_key(&a.alias)));
    let target = super::select::StarScope::from_target_table(table.clone(), alias);
    let mut conflict = target.clone();
    conflict.push_base_rel(table, Some("excluded".to_string()));
    (
        super::select::StarScope::with_outer(target, &[]),
        super::select::StarScope::with_outer(conflict, &[]),
    )
}
