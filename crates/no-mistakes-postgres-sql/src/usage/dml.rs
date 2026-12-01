use super::{scope::Bindings, SqlCatalogUsage};
use sqlparser::ast::{
    FromTable, OutputClause, Statement, TableFactor, TableObject, UpdateTableFromKind,
};

impl SqlCatalogUsage {
    pub(super) fn enter_statement(&mut self, statement: &Statement) {
        let mut bindings = Bindings::default();
        let returning = match statement {
            Statement::Insert(insert) => {
                if let TableObject::TableName(table) = &insert.table {
                    bindings.table(
                        table,
                        insert.table_alias.as_ref().map(|alias| &alias.alias),
                        false,
                    );
                }
                insert.returning.as_deref()
            }
            Statement::Update(update) => {
                bind_target(&mut bindings, &update.table.relation);
                update.returning.as_deref()
            }
            Statement::Delete(delete) => {
                let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) =
                    &delete.from;
                for table in from {
                    bind_target(&mut bindings, &table.relation);
                }
                delete.returning.as_deref()
            }
            Statement::Merge(merge) => {
                bind_target(&mut bindings, &merge.table);
                match &merge.output {
                    Some(OutputClause::Returning { select_items, .. }) => {
                        Some(select_items.as_slice())
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        let mut star = bindings.tables.clone();
        self.relations.extend(star.iter().cloned());
        match statement {
            Statement::Update(update) => {
                if let Some(
                    UpdateTableFromKind::BeforeSet(from) | UpdateTableFromKind::AfterSet(from),
                ) = &update.from
                {
                    for table in from {
                        bindings.joined(table, &self.scope, &mut self.wildcard_relations);
                        super::details::join_reads(table, &mut self.columns);
                    }
                }
            }
            Statement::Delete(delete) => {
                for table in delete.using.iter().flatten() {
                    bindings.joined(table, &self.scope, &mut self.wildcard_relations);
                    super::details::join_reads(table, &mut self.columns);
                }
            }
            Statement::Merge(merge) => {
                if let sqlparser::ast::TableFactor::NestedJoin {
                    table_with_joins, ..
                } = &merge.source
                {
                    super::details::join_reads(table_with_joins, &mut self.columns);
                }
                star.extend(bindings.factor(
                    &merge.source,
                    &self.scope,
                    &mut self.wildcard_relations,
                ));
            }
            _ => {}
        }
        self.scope.bindings.push(bindings);
        if let Some(items) = returning {
            self.project(items, &star);
        }
    }
}

fn bind_target(bindings: &mut Bindings, factor: &TableFactor) {
    if let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = factor
    {
        bindings.table(name, alias.as_ref().map(|alias| &alias.name), false);
    }
}
