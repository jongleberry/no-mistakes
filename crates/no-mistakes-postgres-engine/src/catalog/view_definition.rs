use super::{CatalogView, SchemaCatalog};
use crate::{parse_postgres_sql, PostgresParseError};
use dashmap::DashMap;
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, SetQuantifier, Statement};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) type ViewProjections = DashMap<String, PreparedView>;

#[derive(Debug)]
pub(super) struct PreparedView {
    query: std::sync::OnceLock<Result<Arc<Query>, PostgresParseError>>,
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
            .or_insert_with(|| PreparedView::new(view));
        Some(project(&prepared, view))
    }
}

impl PreparedView {
    fn new(view: &CatalogView) -> Self {
        let query = std::sync::OnceLock::new();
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
                    .and_then(|query| query_columns(query));
                let columns = layout
                    .as_ref()
                    .map(|names| Arc::new(names.iter().cloned().collect()));
                (columns, layout)
            }
        };
        Self {
            query,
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

fn query_columns(query: &Query) -> Option<Vec<String>> {
    query
        .pipe_operators
        .is_empty()
        .then(|| columns(&query.body))
        .flatten()
}

fn columns(body: &SetExpr) -> Option<Vec<String>> {
    match body {
        SetExpr::Select(select) => select.projection.iter().map(column_name).collect(),
        SetExpr::Query(query) => query_columns(query),
        SetExpr::SetOperation {
            left,
            set_quantifier,
            ..
        } if !matches!(
            set_quantifier,
            SetQuantifier::ByName | SetQuantifier::AllByName | SetQuantifier::DistinctByName
        ) =>
        {
            columns(left)
        }
        _ => None,
    }
}

fn column_name(item: &SelectItem) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
        SelectItem::UnnamedExpr(expr) => match unwrap_expr(expr) {
            Expr::Identifier(ident) => Some(ident_key(ident)),
            Expr::CompoundIdentifier(parts) => parts.last().map(ident_key),
            _ => None,
        },
        _ => None,
    }
}
