use super::names::{normalize_table_name, split_name};
use super::trigger_functions::TriggerFunctions;
use super::trigger_writes::Writes;
use super::{CatalogFunction, SchemaCatalog};
use no_mistakes_postgres_sql::parse;
use sqlparser::ast::{Query, Statement, Visit, Visitor};
use std::{collections::BTreeMap, ops::ControlFlow};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogTriggerBodyKind {
    pub function: String,
    pub row_lock: bool,
    pub cross_table_write: bool,
}

impl SchemaCatalog {
    pub fn trigger_body_kinds(&self) -> &[CatalogTriggerBodyKind] {
        self.projections().trigger_body_kinds.get_or_init(|| {
            let bindings = TriggerFunctions::new(self);
            let mut parsed = BTreeMap::new();
            let mut kinds = BTreeMap::new();
            for table in self.logical_tables() {
                for trigger in &table.triggers {
                    let Some(function) = bindings.resolve(table, trigger) else {
                        continue;
                    };
                    let activity = parsed
                        .entry(&function.key)
                        .or_insert_with(|| activity(function));
                    let kind =
                        kinds
                            .entry(&function.key)
                            .or_insert_with(|| CatalogTriggerBodyKind {
                                function: function.key.clone(),
                                ..Default::default()
                            });
                    kind.row_lock |= activity.row_lock;
                    kind.cross_table_write |= activity
                        .writes
                        .0
                        .iter()
                        .any(|write| writes_other_table(self, &table.name, &write.relation));
                }
            }
            kinds.into_values().collect()
        })
    }
}

fn writes_other_table(catalog: &SchemaCatalog, table: &str, relation: &str) -> bool {
    if catalog.declared_schema().is_none() && split_name(relation).0.is_some() {
        return normalize_table_name(relation) != normalize_table_name(table);
    }
    catalog
        .relation(relation)
        .map_or(relation != table, |target| target.name != table)
}

fn activity(function: &CatalogFunction) -> Activity {
    let Some(body) = &function.body else {
        return Activity::default();
    };
    let statements = match function.language.as_deref() {
        Some("sql") => parse::parse_postgres_sql(body).unwrap_or_default(),
        Some("plpgsql") => parse::parse_postgres_body_with_function_sources(body)
            .into_iter()
            .map(|item| item.statement)
            .collect(),
        _ => Vec::new(),
    };
    let mut activity = Activity::default();
    for statement in statements {
        let _ = statement.visit(&mut activity);
    }
    activity
}

#[derive(Default)]
struct Activity {
    row_lock: bool,
    writes: Writes,
}

impl Visitor for Activity {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        self.writes.pre_visit_statement(statement)
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.row_lock |= !query.locks.is_empty();
        ControlFlow::Continue(())
    }
}
