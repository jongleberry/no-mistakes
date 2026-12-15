use super::from_state::format_scoped_reference;
use super::names::{normalize_table_name, split_key, split_name};
use super::trigger_functions::TriggerFunctions;
use super::trigger_writes::Writes;
use super::{CatalogFunction, SchemaCatalog};
use no_mistakes_postgres_sql::erased_visit_capture::VisitCaptured;
use no_mistakes_postgres_sql::parse;
use sqlparser::ast::{Query, Statement, Visitor};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::ControlFlow,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogTriggerBodyKind {
    pub function: String,
    pub row_lock: bool,
    pub cross_table_write: bool,
}

#[derive(Debug)]
pub(super) struct TriggerBodyKinds {
    kinds: Vec<CatalogTriggerBodyKind>,
    unresolved: BTreeSet<Option<(String, bool)>>,
}

impl SchemaCatalog {
    pub fn trigger_body_kinds(&self) -> anyhow::Result<&[CatalogTriggerBodyKind]> {
        Ok(&self.trigger_body_analysis()?.kinds)
    }

    pub fn migration_trigger_functions_unresolved(
        &self,
        excluded: impl Fn(&str, bool) -> bool,
    ) -> anyhow::Result<bool> {
        Ok(self.migration_anchor().is_some()
            && self.trigger_body_analysis()?.unresolved.iter().any(|name| {
                name.as_ref()
                    .is_none_or(|(key, bare)| !excluded(key, *bare))
            }))
    }

    fn trigger_body_analysis(&self) -> anyhow::Result<&TriggerBodyKinds> {
        self.projections()
            .trigger_body_kinds
            .get_or_init(|| {
                let bindings = TriggerFunctions::new(self);
                let mut parsed = BTreeMap::new();
                let mut kinds = BTreeMap::new();
                let mut unresolved = BTreeSet::new();
                for table in self.logical_tables() {
                    for trigger in &table.triggers {
                        let Some(function) = bindings.resolve(table, trigger) else {
                            unresolved.insert(bindings.identity(table, trigger).map(|identity| {
                                trigger_function_key(identity, self.declared_schema())
                            }));
                            continue;
                        };
                        let activity = parsed
                            .entry(&function.key)
                            .or_insert_with(|| activity(function));
                        let activity = with_function(activity, &function.key)?;
                        let kind =
                            kinds
                                .entry(&function.key)
                                .or_insert_with(|| CatalogTriggerBodyKind {
                                    function: function.key.clone(),
                                    ..Default::default()
                                });
                        kind.row_lock |= activity.row_lock;
                        kind.cross_table_write |=
                            activity.writes.0.iter().any(|write| {
                                writes_other_table(self, &table.name, &write.relation)
                            });
                    }
                }
                Ok(TriggerBodyKinds {
                    kinds: kinds.into_values().collect(),
                    unresolved,
                })
            })
            .as_ref()
            .map_err(|reason| anyhow::anyhow!("{reason}"))
    }
}

fn trigger_function_key(identity: &str, selected_schema: Option<&str>) -> (String, bool) {
    let (schema, name) = split_key(identity);
    // A bare reference from a saved catalog does not establish the function's owner.
    let key = schema.as_deref().map_or_else(
        || no_mistakes_postgres_sql::idents::pg_quote_ident(&name),
        |schema| format_scoped_reference(schema, &name, selected_schema),
    );
    (format!("{key}()"), schema.is_none())
}

fn writes_other_table(catalog: &SchemaCatalog, table: &str, relation: &str) -> bool {
    if catalog.declared_schema().is_none() && split_name(relation).0.is_some() {
        return normalize_table_name(relation) != normalize_table_name(table);
    }
    catalog
        .relation(relation)
        .map_or(relation != table, |target| target.name != table)
}

fn activity(function: &CatalogFunction) -> Result<Activity, &'static str> {
    let Some(body) = &function.body else {
        return Ok(Activity::default());
    };
    let statements = match function.language.as_deref() {
        Some("sql") => parse::parse_postgres_sql(body).unwrap_or_default(),
        Some("plpgsql") => parse::parse_postgres_body_with_function_sources(body)
            .into_iter()
            .map(|item| item.statement)
            .collect(),
        _ => Vec::new(),
    };
    visit_body(&statements, Activity::default())
}

pub(super) fn visit_body<T: Visitor<Break = &'static str>>(
    statements: &[Statement],
    mut visitor: T,
) -> Result<T, &'static str> {
    for statement in statements {
        if matches!(statement, Statement::Prepare { .. }) {
            continue;
        }
        if let ControlFlow::Break(reason) = statement.visit_captured(&mut visitor) {
            return Err(reason);
        }
    }
    Ok(visitor)
}

pub(super) fn with_function<'a, T>(
    analysis: &'a Result<T, &'static str>,
    function: &str,
) -> Result<&'a T, String> {
    analysis
        .as_ref()
        .map_err(|reason| format!("trigger function {function}: {reason}"))
}

#[derive(Default)]
struct Activity {
    row_lock: bool,
    writes: Writes,
}

impl Visitor for Activity {
    type Break = &'static str;

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<Self::Break> {
        self.writes.pre_visit_statement(statement)
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<Self::Break> {
        self.row_lock |= !query.locks.is_empty();
        ControlFlow::Continue(())
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[test]
fn trigger_activity_excludes_prepared_payloads() {
    let sql = include_str!("../../../../fixtures/postgres/catalog/trigger-prepare.sql");
    let statements = parse::parse_postgres_sql(sql).unwrap();
    let activity = visit_body(&statements, Activity::default()).ok().unwrap();

    assert!(!activity.row_lock);
    assert_eq!(activity.writes.0.len(), 1);
    assert_eq!(activity.writes.0[0].relation, "jobs");
}
