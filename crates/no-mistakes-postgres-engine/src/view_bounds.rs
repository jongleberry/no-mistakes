use crate::statements::{PredicateProjection as Projection, SqlBoundItem, SqlSelectFact};
use crate::{CatalogView, PostgresParseError, SchemaCatalog};
use sqlparser::ast::{BinaryOperator, Expr, Query, TableFactor};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashSet};

mod constants;
mod joins;
mod keys;
mod queries;
mod scalar;
mod view_pushdown;

type LookupProof = fn(&mut Vec<SqlBoundItem>, &mut Vec<bool>, &BTreeSet<String>, &SchemaCatalog);

pub const BOUNDED_VIEW_MARKER: &str = "__no_mistakes_bounded_view__";

pub struct BoundedViewAnalysis {
    pub selects: Vec<SqlSelectFact>,
    pub pushed_views: BTreeMap<(String, String, usize), BTreeSet<String>>,
}

pub fn bounded_view_selects(
    view: &CatalogView,
    functions: &[String],
    catalog: &SchemaCatalog,
    lookup: LookupProof,
) -> Result<Vec<SqlSelectFact>, PostgresParseError> {
    bounded_view_analysis(view, functions, catalog, &BTreeSet::new(), lookup).map(|a| a.selects)
}

pub fn bounded_view_analysis(
    view: &CatalogView,
    functions: &[String],
    catalog: &SchemaCatalog,
    pushed_columns: &BTreeSet<String>,
    lookup: LookupProof,
) -> Result<BoundedViewAnalysis, PostgresParseError> {
    let query = constants::inline(&*catalog.try_view_query(&view.name)?, functions);
    let projection = Bounds {
        functions,
        catalog,
        unsupported: Cell::new(false),
        queries: RefCell::new(HashSet::new()),
    };
    let mut selects = Vec::new();
    crate::statements::collect_select_query_projected(
        &view.definition,
        &query,
        &[],
        false,
        false,
        crate::statements::select_policy(None, &projection),
        &mut selects,
    );
    if projection.unsupported.get() || !queries::complete(&query, &projection.queries.borrow()) {
        return Err(unsupported());
    }
    view_pushdown::apply_pushed_keys(view, &query, pushed_columns, &mut selects, catalog);
    let pushed = joins::project(
        &query,
        &crate::statements::lookup_bound_query(&query),
        &mut selects,
        catalog,
        functions,
        lookup,
    );
    Ok(BoundedViewAnalysis {
        selects,
        pushed_views: pushed.0,
    })
}

fn unsupported() -> PostgresParseError {
    PostgresParseError {
        message:
            "expected a static SELECT definition without TABLE query arms, parenthesized joins, unsupported FROM factors (functions, sampling, renamed table columns), or unsupported subquery clauses"
                .into(),
    }
}

struct Bounds<'a> {
    functions: &'a [String],
    catalog: &'a SchemaCatalog,
    unsupported: Cell<bool>,
    queries: RefCell<HashSet<*const Query>>,
}

impl Projection for Bounds<'_> {
    fn relation_name(&self, name: &sqlparser::ast::ObjectName, _: String) -> String {
        no_mistakes_postgres_sql::idents::object_name_identity(name)
    }

    fn qualifier_matches(&self, table: &str, qualifier: &str) -> bool {
        no_mistakes_postgres_sql::idents::relation_suffix_name(table) == qualifier
    }

    fn table_arm(&self) {
        self.unsupported.set(true);
    }

    fn inspect_query(&self, query: &Query) {
        self.queries.borrow_mut().insert(std::ptr::from_ref(query));
    }

    fn inspect_factor(&self, factor: &TableFactor) {
        let supported = match factor {
            TableFactor::Table {
                name: _,
                args: None,
                sample: None,
                version: None,
                json_path: None,
                with_ordinality: false,
                with_hints,
                partitions,
                index_directives,
                inheritance: None,
                alias,
            } => {
                with_hints.is_empty()
                    && partitions.is_empty()
                    && index_directives.is_empty()
                    && alias.as_ref().is_none_or(|alias| alias.columns.is_empty())
            }
            TableFactor::Derived {
                lateral: _,
                subquery: _,
                alias: _,
                sample: None,
            } => true,
            _ => false,
        };
        if !supported {
            self.unsupported.set(true);
        }
    }

    fn map<'a>(
        &self,
        predicate: &Expr,
        other: Option<&Expr>,
        table: &str,
        column: String,
        proven: bool,
        peers: impl Iterator<Item = &'a str>,
    ) -> Option<(String, bool)> {
        let table = self.catalog.bounded_relation(table)?;
        if !proven
            && peers.into_iter().any(|peer| {
                self.catalog
                    .bounded_relation(peer)
                    .is_none_or(|peer| peer.columns.iter().any(|info| info.name == column))
            })
        {
            return None;
        }
        let accepted = match no_mistakes_postgres_sql::idents::unwrap_expr(predicate) {
            Expr::BinaryOp {
                op: BinaryOperator::Eq,
                ..
            } => {
                other.is_some_and(|value| scalar::configured_function(value, self.functions))
                    && keys::key_column(self.catalog, table, &column)
            }
            Expr::BinaryOp {
                op:
                    BinaryOperator::Gt
                    | BinaryOperator::GtEq
                    | BinaryOperator::Lt
                    | BinaryOperator::LtEq,
                ..
            } => {
                other.is_some_and(|value| {
                    scalar::scalar(value, self.functions)
                        && (!scalar::uses_configured_function(value, self.functions)
                            || !self.catalog.has_inheritance_descendants(&table.name))
                }) && keys::indexed_column(self.catalog, table, &column)
            }
            Expr::Between {
                low,
                high,
                negated: false,
                ..
            } => {
                scalar::scalar(low, self.functions)
                    && scalar::scalar(high, self.functions)
                    && (!(scalar::uses_configured_function(low, self.functions)
                        || scalar::uses_configured_function(high, self.functions))
                        || !self.catalog.has_inheritance_descendants(&table.name))
                    && keys::indexed_column(self.catalog, table, &column)
            }
            _ => false,
        };
        accepted.then(|| (BOUNDED_VIEW_MARKER.to_string(), true))
    }
}
