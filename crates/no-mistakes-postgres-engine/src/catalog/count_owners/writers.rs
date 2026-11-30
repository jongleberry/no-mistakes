use super::shape::{self, Increment};
use crate::catalog::{
    trigger_body_kinds::visit_body, trigger_functions::TriggerFunctions, trigger_writes::Writes,
    CatalogFunction, CatalogObjectRef, CatalogTriggerWrite, SchemaCatalog, TriggerEvent,
};
use no_mistakes_postgres_sql::{idents::relation_suffix_key, parse::parse_postgres_sql};
use sqlparser::ast::{Expr, Statement, Visitor};
use std::{
    collections::{btree_map::Entry, BTreeMap, BTreeSet},
    ops::ControlFlow,
};

type TriggerKey<'a> = (&'a String, &'a String);
type Increments<'a> = BTreeMap<TriggerKey<'a>, &'a Increment>;

pub(super) struct WriterCounts {
    exact: BTreeMap<String, BTreeMap<String, usize>>,
    entire_table: BTreeSet<String>,
}

impl WriterCounts {
    pub(super) fn has_one(&self, table: &str, column: &str) -> bool {
        !self.entire_table.contains(table)
            && self
                .exact
                .get(table)
                .and_then(|columns| columns.get(column))
                == Some(&1)
    }

    fn record(&mut self, relation: &str, write: &CatalogTriggerWrite) {
        if write.event != TriggerEvent::Update || write.columns.is_empty() {
            self.entire_table.insert(relation.into());
        } else {
            let columns = self.exact.entry(relation.into()).or_default();
            for column in &write.columns {
                *columns.entry(column.clone()).or_default() += 1;
            }
        }
    }
}

struct Effects {
    increment: Option<Increment>,
    writes: Vec<CatalogTriggerWrite>,
}

pub(super) fn collect<'a>(
    catalog: &'a SchemaCatalog,
    diagnostics: &mut Vec<(CatalogObjectRef, String)>,
) -> Collected<'a> {
    let initial_diagnostic_count = diagnostics.len();
    let functions = TriggerFunctions::new(catalog);
    let mut parsed = BTreeMap::new();
    let mut resolved = Vec::new();
    let mut counts = WriterCounts {
        exact: BTreeMap::new(),
        entire_table: BTreeSet::new(),
    };
    for table in catalog.tables() {
        for trigger in &table.triggers {
            let object = || CatalogObjectRef::Trigger {
                table: table.name.clone(),
                trigger: trigger.name.clone(),
            };
            let Some(function) = functions.resolve(table, trigger) else {
                diagnostics.push((
                    object(),
                    format!(
                        "trigger function {} could not be resolved",
                        trigger.function
                    ),
                ));
                continue;
            };
            let parsed_effects = match parsed.entry(&function.key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(effects(function)),
            };
            let parsed_effects = match parsed_effects {
                Ok(effects) => effects,
                Err(reason) => {
                    diagnostics.push((
                        object(),
                        format!("trigger function {}: {reason}", function.key),
                    ));
                    continue;
                }
            };
            resolved.push(((&table.name, &trigger.name), &function.key));
            for write in &parsed_effects.writes {
                record_write(catalog, &mut counts, write);
            }
        }
    }
    Collected {
        parsed,
        resolved,
        counts,
        complete: diagnostics.len() == initial_diagnostic_count,
    }
}

pub(super) struct Collected<'a> {
    parsed: BTreeMap<&'a String, Result<Effects, &'static str>>,
    resolved: Vec<(TriggerKey<'a>, &'a String)>,
    pub(super) counts: WriterCounts,
    pub(super) complete: bool,
}

impl Collected<'_> {
    pub(super) fn increments(&self) -> Increments<'_> {
        self.resolved
            .iter()
            .filter_map(|(trigger, function)| {
                Some((
                    *trigger,
                    self.parsed[function].as_ref().ok()?.increment.as_ref()?,
                ))
            })
            .collect()
    }
}

fn record_write(catalog: &SchemaCatalog, counts: &mut WriterCounts, write: &CatalogTriggerWrite) {
    let bare = relation_suffix_key(&write.relation);
    if bare != write.relation {
        if let Some(target) = catalog.relation(&write.relation) {
            counts.record(&target.name, write);
        }
        return;
    }
    for target in catalog.logical_tables() {
        let identity = crate::catalog::names::normalize_table_name(&target.name);
        if relation_suffix_key(&identity) == bare {
            counts.record(&target.name, write);
        }
    }
}

fn effects(function: &CatalogFunction) -> Result<Effects, &'static str> {
    let body = function
        .body
        .as_deref()
        .ok_or("trigger function body is missing")?;
    let (statements, increment) = match function.language.as_deref() {
        Some("plpgsql") => {
            let statements =
                shape::plain_block(body).ok_or("trigger body is not a supported PL/pgSQL block")?;
            let increment = shape::increment(&statements);
            (statements, increment)
        }
        Some("sql") => (
            parse_postgres_sql(body).map_err(|_| "trigger function SQL could not be parsed")?,
            None,
        ),
        _ => return Err("trigger function language has no write analysis"),
    };
    let writes = visit_body(&statements, StaticWrites::default())?.writes.0;
    Ok(Effects { increment, writes })
}

#[derive(Default)]
struct StaticWrites {
    writes: Writes,
}

impl Visitor for StaticWrites {
    type Break = &'static str;

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<Self::Break> {
        match statement {
            Statement::Insert(_)
            | Statement::Update(_)
            | Statement::Delete(_)
            | Statement::Merge(_)
            | Statement::Query(_)
            | Statement::Return(_) => self.writes.pre_visit_statement(statement),
            _ => ControlFlow::Break("trigger statement effects are unknown"),
        }
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<Self::Break> {
        if matches!(expr, Expr::Function(_)) {
            ControlFlow::Break("trigger function calls may have indirect effects")
        } else {
            ControlFlow::Continue(())
        }
    }
}
