use super::{trigger_functions::TriggerFunctions, SchemaCatalog, TriggerEvent};
use no_mistakes_postgres_sql::dml::writes::names;
use no_mistakes_postgres_sql::idents::object_name_identity;
use sqlparser::ast::{
    FromTable, MergeAction, MergeUpdateKind, OnConflictAction, OnInsert, Statement, Visit, Visitor,
};
use std::{collections::BTreeMap, ops::ControlFlow};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogTriggerWrites {
    pub source_relation: String,
    pub events: Vec<TriggerEvent>,
    pub update_columns: Vec<String>,
    pub writes: Vec<CatalogTriggerWrite>,
}
pub use no_mistakes_postgres_sql::CatalogTriggerWrite;

impl SchemaCatalog {
    pub fn trigger_write_effects(&self) -> anyhow::Result<&[CatalogTriggerWrites]> {
        self.projections()
            .trigger_writes
            .get_or_init(|| {
                let functions = TriggerFunctions::new(self);
                let mut parsed_writes = BTreeMap::new();
                let mut out = Vec::new();
                for table in self.tables() {
                    for trigger in &table.triggers {
                        if trigger.when.is_some() {
                            continue;
                        }
                        let Some(function) = functions.resolve(table, trigger) else {
                            continue;
                        };
                        let writes = parsed_writes.entry(&function.key).or_insert_with(|| {
                            function_writes(function.body.as_deref(), function.language.as_deref())
                        });
                        let writes = writes.as_ref().map_err(|reason| {
                            format!("trigger function {}: {reason}", function.key)
                        })?;
                        if !writes.is_empty() {
                            out.push(CatalogTriggerWrites {
                                source_relation: table.name.clone(),
                                events: trigger.events.clone(),
                                update_columns: trigger.update_columns.clone(),
                                writes: writes.clone(),
                            });
                        }
                    }
                }
                Ok(out)
            })
            .as_ref()
            .map(Vec::as_slice)
            .map_err(|reason| anyhow::anyhow!("{reason}"))
    }
}

fn function_writes(
    body: Option<&str>,
    language: Option<&str>,
) -> Result<Vec<CatalogTriggerWrite>, &'static str> {
    let sql = match (language, body) {
        (Some("sql"), body) => body,
        (Some("plpgsql"), body) => body.and_then(procedural_sql),
        _ => None,
    };
    let Some(statements) =
        sql.and_then(|sql| no_mistakes_postgres_sql::parse::parse_postgres_sql(sql).ok())
    else {
        return Ok(Vec::new());
    };
    if statements.iter().any(|statement| {
        !matches!(
            statement,
            Statement::Insert(_)
                | Statement::Update(_)
                | Statement::Delete(_)
                | Statement::Merge(_)
                | Statement::Query(_)
        )
    }) {
        return Ok(Vec::new());
    }
    let mut collector = Writes(Vec::new());
    for statement in statements {
        if let ControlFlow::Break(reason) = statement.visit(&mut collector) {
            return Err(reason);
        }
    }
    Ok(collector.0)
}

fn procedural_sql(body: &str) -> Option<&str> {
    let body = body.trim();
    let body = strip_word(body, "begin")?.trim();
    let body = body.trim_end_matches(';').trim_end();
    let end = body.len().checked_sub(3)?;
    if !body.get(end..)?.eq_ignore_ascii_case("end") {
        return None;
    }
    let body = body[..end].trim_end();
    let previous = body.trim_end_matches(';').trim_end();
    let start = previous.rfind(';').map_or(0, |index| index + 1);
    let tail = previous[start..].trim();
    let value = strip_word(tail, "return")?.trim();
    if !["new", "old", "null"]
        .iter()
        .any(|item| value.eq_ignore_ascii_case(item))
    {
        return None;
    }
    Some(&previous[..start])
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    super::function_body::is_word_at(text, 0, word).then(|| &text[word.len()..])
}

#[derive(Default)]
pub(super) struct Writes(pub(super) Vec<CatalogTriggerWrite>);
impl Writes {
    fn push(&mut self, relation: String, event: TriggerEvent, columns: Vec<String>) {
        self.0.push(CatalogTriggerWrite {
            relation,
            event,
            columns,
        });
    }
}
impl Visitor for Writes {
    type Break = &'static str;
    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<Self::Break> {
        match statement {
            Statement::Insert(insert) => {
                let Some(table) = names::table_object_name(&insert.table) else {
                    return ControlFlow::Break("INSERT target is not a named table");
                };
                self.push(table.clone(), TriggerEvent::Insert, Vec::new());
                if let Some(OnInsert::OnConflict(conflict)) = &insert.on {
                    if let OnConflictAction::DoUpdate(update) = &conflict.action {
                        self.push(table, TriggerEvent::Update, columns(&update.assignments));
                    }
                }
            }
            Statement::Update(update) => {
                if let Some(table) = names::table_with_joins_name(&update.table) {
                    self.push(table, TriggerEvent::Update, columns(&update.assignments));
                }
            }
            Statement::Merge(merge) => {
                let sqlparser::ast::TableFactor::Table { name, .. } = &merge.table else {
                    return ControlFlow::Continue(());
                };
                let table = object_name_identity(name);
                for clause in &merge.clauses {
                    let (event, columns) = match &clause.action {
                        MergeAction::Insert(_) => (TriggerEvent::Insert, Vec::new()),
                        MergeAction::Update(update) => {
                            let columns = match &update.kind {
                                MergeUpdateKind::Set(assignments) => columns(assignments),
                                MergeUpdateKind::Wildcard => Vec::new(),
                            };
                            (TriggerEvent::Update, columns)
                        }
                        MergeAction::Delete { .. } => (TriggerEvent::Delete, Vec::new()),
                        MergeAction::DoNothing { .. } => continue,
                    };
                    self.push(table.clone(), event, columns);
                }
            }
            Statement::Delete(delete) => {
                let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) =
                    &delete.from;
                for table in from {
                    if let sqlparser::ast::TableFactor::Table { name, .. } = &table.relation {
                        self.push(object_name_identity(name), TriggerEvent::Delete, Vec::new());
                    }
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
fn columns(assignments: &[sqlparser::ast::Assignment]) -> Vec<String> {
    assignments
        .iter()
        .flat_map(|value| names::assignment_base_column_keys(&value.target))
        .collect()
}
