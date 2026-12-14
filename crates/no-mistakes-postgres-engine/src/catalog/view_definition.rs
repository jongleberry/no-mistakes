use super::{projection_cache::RecoveredView, CatalogView, SchemaCatalog};
use crate::{parse_postgres_sql, PostgresParseError};
use dashmap::DashMap;
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use sqlparser::ast::{Query, Statement};
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

mod layout;
#[cfg(test)]
mod tests;

pub(super) type ViewProjections = DashMap<String, PreparedView>;

#[derive(Debug)]
pub(super) struct PreparedView {
    query: OnceLock<Result<Arc<Query>, PostgresParseError>>,
    pub(super) recovered_reads: Option<Arc<SqlCatalogUsage>>,
    count_owner_safe: bool,
    columns: Option<Arc<BTreeSet<String>>>,
    layout: Option<Arc<[String]>>,
}

impl SchemaCatalog {
    pub fn view_query(&self, name: &str) -> Option<Arc<Query>> {
        self.project_view(name, |prepared, view| {
            prepared.query(view).as_ref().ok().cloned()
        })
        .flatten()
    }

    pub fn try_view_query(&self, name: &str) -> Result<Arc<Query>, PostgresParseError> {
        self.project_view(name, |prepared, view| prepared.query(view).clone())
            .unwrap_or_else(|| {
                Err(PostgresParseError {
                    message: format!("unknown catalog view {name}"),
                })
            })
    }

    pub(super) fn count_owner_view_query(
        &self,
        name: &str,
    ) -> Result<(Arc<Query>, bool), PostgresParseError> {
        self.project_view(name, |prepared, view| {
            if prepared.count_owner_safe {
                prepared
                    .query(view)
                    .clone()
                    .map(|query| (query, prepared.recovered_reads.is_some()))
            } else {
                Err(PostgresParseError {
                    message:
                        "recovered view definition differs in predicate or aggregate semantics"
                            .into(),
                })
            }
        })
        .unwrap_or_else(|| {
            Err(PostgresParseError {
                message: format!("unknown catalog view {name}"),
            })
        })
    }

    pub fn view_column_names(&self, name: &str) -> Option<Arc<BTreeSet<String>>> {
        self.project_view(name, |prepared, _| prepared.columns.clone())
            .flatten()
    }

    pub fn view_column_layout(&self, name: &str) -> Option<Arc<[String]>> {
        self.project_view(name, |prepared, _| prepared.layout.clone())
            .flatten()
    }

    fn project_view<T>(
        &self,
        name: &str,
        project: impl FnOnce(&PreparedView, &CatalogView) -> T,
    ) -> Option<T> {
        let view = self.view_relation(name)?;
        let cache = self
            .projections()
            .view_projections
            .get_or_init(Default::default);
        let prepared = cache
            .entry(view.name.clone())
            .or_insert_with(|| PreparedView::new(view, None));
        Some(project(&prepared, view))
    }
}

impl PreparedView {
    pub(super) fn new(view: &CatalogView, recovered: Option<RecoveredView>) -> Self {
        let (query, recovered_reads, count_owner_safe) = match recovered {
            Some(view) => (
                OnceLock::from(Ok(Arc::from(view.query))),
                Some(Arc::new(view.reads)),
                view.count_owner_safe,
            ),
            None => (OnceLock::new(), None, true),
        };
        let (columns, layout) = match &view.columns {
            Some(columns) => (
                Some(Arc::new(columns.keys().cloned().collect())),
                super::view_columns::layout(columns),
            ),
            None => {
                let layout = query
                    .get_or_init(|| parse_query(&view.definition))
                    .as_ref()
                    .ok()
                    .and_then(|query| layout::query_columns(query));
                let columns = layout
                    .as_ref()
                    .map(|names| Arc::new(names.iter().cloned().collect()));
                (columns, layout)
            }
        };
        Self {
            query,
            recovered_reads,
            count_owner_safe,
            columns,
            layout: layout.map(Arc::from),
        }
    }

    fn query(&self, view: &CatalogView) -> &Result<Arc<Query>, PostgresParseError> {
        self.query.get_or_init(|| parse_query(&view.definition))
    }
}

fn parse_query(definition: &str) -> Result<Arc<Query>, PostgresParseError> {
    let mut statements = parse_postgres_sql(definition)?.into_iter();
    match (statements.next(), statements.next()) {
        (Some(Statement::Query(query)), None) => Ok(Arc::from(query)),
        _ => Err(PostgresParseError {
            message: "expected one static SELECT view definition".into(),
        }),
    }
}
