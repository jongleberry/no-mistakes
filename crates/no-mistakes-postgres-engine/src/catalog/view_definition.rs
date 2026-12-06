use super::SchemaCatalog;
use crate::{parse_postgres_sql, PostgresParseError};
use dashmap::DashMap;
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SetExpr, SetQuantifier, Statement, TableAliasColumnDef,
    TableFactor,
};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) type ViewProjections = DashMap<String, Result<PreparedView, PostgresParseError>>;

#[derive(Debug)]
pub(super) struct PreparedView {
    query: Arc<Query>,
    columns: Option<Arc<BTreeSet<String>>>,
    layout: Option<Arc<[String]>>,
}

impl SchemaCatalog {
    pub fn view_query(&self, name: &str) -> Option<Arc<Query>> {
        self.project_view(name, |view| {
            view.as_ref().ok().map(|view| Arc::clone(&view.query))
        })
        .flatten()
    }

    pub fn try_view_query(&self, name: &str) -> Result<Arc<Query>, PostgresParseError> {
        self.project_view(name, |view| {
            view.as_ref()
                .map(|view| Arc::clone(&view.query))
                .map_err(Clone::clone)
        })
        .unwrap_or_else(|| {
            Err(PostgresParseError {
                message: format!("unknown catalog view {name}"),
            })
        })
    }

    pub fn view_column_names(&self, name: &str) -> Option<Arc<BTreeSet<String>>> {
        self.project_view(name, |view| {
            view.as_ref().ok().and_then(|view| view.columns.clone())
        })
        .flatten()
    }

    pub fn view_column_layout(&self, name: &str) -> Option<Arc<[String]>> {
        self.project_view(name, |view| {
            view.as_ref().ok().and_then(|view| view.layout.clone())
        })
        .flatten()
    }

    fn project_view<T>(
        &self,
        name: &str,
        project: impl FnOnce(&Result<PreparedView, PostgresParseError>) -> T,
    ) -> Option<T> {
        let view = self.view_relation(name)?;
        let cache = self
            .projections()
            .view_projections
            .get_or_init(Default::default);
        let prepared = cache
            .entry(view.name.clone())
            .or_insert_with(|| prepare(&view.definition));
        Some(project(&prepared))
    }
}

fn prepare(definition: &str) -> Result<PreparedView, PostgresParseError> {
    let mut statements = parse_postgres_sql(definition)?.into_iter();
    let query = match (statements.next(), statements.next()) {
        (Some(Statement::Query(query)), None) => query,
        _ => {
            return Err(PostgresParseError {
                message: "expected one static SELECT view definition".into(),
            })
        }
    };
    let layout = query_columns(&query);
    Ok(PreparedView {
        columns: layout
            .as_ref()
            .map(|names| Arc::new(names.iter().cloned().collect())),
        layout: layout.map(Arc::from),
        query: Arc::from(query),
    })
}

fn query_columns(query: &Query) -> Option<Vec<String>> {
    query
        .pipe_operators
        .is_empty()
        .then(|| columns(&query.body, &[]))
        .flatten()
}

fn columns(body: &SetExpr, aliases: &[TableAliasColumnDef]) -> Option<Vec<String>> {
    match body {
        SetExpr::Select(select) => select_columns(select, aliases),
        SetExpr::Query(query) if query.pipe_operators.is_empty() => columns(&query.body, aliases),
        SetExpr::SetOperation {
            left,
            set_quantifier,
            ..
        } if !matches!(
            set_quantifier,
            SetQuantifier::ByName | SetQuantifier::AllByName | SetQuantifier::DistinctByName
        ) =>
        {
            columns(left, aliases)
        }
        _ => None,
    }
}

fn select_columns(select: &Select, aliases: &[TableAliasColumnDef]) -> Option<Vec<String>> {
    if let [SelectItem::Wildcard(options)] = select.projection.as_slice() {
        if *options == Default::default() {
            return derived_columns(select, aliases);
        }
    }
    select
        .projection
        .iter()
        .enumerate()
        .map(|(index, item)| match item {
            SelectItem::ExprWithAlias { .. } | SelectItem::UnnamedExpr(_) => aliases
                .get(index)
                .map(|alias| ident_key(&alias.name))
                .or_else(|| column_name(item)),
            _ => None,
        })
        .collect()
}

fn derived_columns(select: &Select, aliases: &[TableAliasColumnDef]) -> Option<Vec<String>> {
    let [source] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::Derived {
        subquery,
        alias: Some(alias),
        ..
    } = &source.relation
    else {
        return None;
    };
    if !source.joins.is_empty() || !subquery.pipe_operators.is_empty() {
        return None;
    }
    let mut layout = columns(&subquery.body, &alias.columns)?;
    for (name, alias) in layout.iter_mut().zip(aliases) {
        *name = ident_key(&alias.name);
    }
    Some(layout)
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
