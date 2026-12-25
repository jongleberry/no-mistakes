use super::super::compile::Shape;
use super::super::expr::{
    expr_calls_function, is_generated_column, parse_column_expression, CompiledFunctionName,
};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use regex::Captures;

pub(super) struct ShapeMatch<'a> {
    pub(super) matched: bool,
    pub(super) captures: Vec<Captures<'a>>,
    pub(super) unanalyzable: Vec<String>,
}

pub(super) fn evaluate_match<'a>(
    shape: &Shape,
    table: &'a CatalogTable,
    catalog: &SchemaCatalog,
) -> ShapeMatch<'a> {
    if !shape.table_pattern.is_match(&table.name) {
        return ShapeMatch::not_matched();
    }
    let eligible =
        |column: &&CatalogColumn| !shape.stored_columns_only || !is_generated_column(column);
    if !shape.match_columns.iter().all(|name| {
        table
            .columns
            .iter()
            .filter(eligible)
            .any(|col| col.name == *name)
    }) {
        return ShapeMatch::not_matched();
    }
    let captures = match match_column_captures(shape, table, eligible) {
        Some(captures) => captures,
        None => return ShapeMatch::not_matched(),
    };
    let Some(expected_fn) = &shape.match_primary_key_default_function else {
        return ShapeMatch {
            matched: true,
            captures,
            unanalyzable: Vec::new(),
        };
    };
    let (matched, unanalyzable) = match_primary_key_default(table, catalog, expected_fn, eligible);
    ShapeMatch {
        matched,
        captures,
        unanalyzable,
    }
}

fn match_column_captures<'a>(
    shape: &Shape,
    table: &'a CatalogTable,
    eligible: impl Fn(&&CatalogColumn) -> bool,
) -> Option<Vec<Captures<'a>>> {
    let Some(pattern) = &shape.match_column_pattern else {
        return Some(Vec::new());
    };
    let matched: Vec<_> = table
        .columns
        .iter()
        .filter(eligible)
        .filter_map(|column| pattern.captures(&column.name))
        .collect();
    (!matched.is_empty()).then_some(matched)
}

fn match_primary_key_default(
    table: &CatalogTable,
    catalog: &SchemaCatalog,
    expected_fn: &CompiledFunctionName,
    eligible: impl Fn(&&CatalogColumn) -> bool,
) -> (bool, Vec<String>) {
    if !catalog.shape_category_known(&table.name, Category::Columns)
        || !catalog.shape_primary_key_known(&table.name)
    {
        return (false, Vec::new());
    }
    let Some(primary_key) = table.primary_key.as_ref().filter(|cols| !cols.is_empty()) else {
        return (false, Vec::new());
    };
    let mut matched = false;
    let mut unanalyzable = Vec::new();
    for pk_name in primary_key {
        let Some(raw) = table
            .columns
            .iter()
            .filter(&eligible)
            .find(|col| col.name == *pk_name)
            .and_then(|col| col.default_expression.as_deref())
        else {
            continue;
        };
        match parse_column_expression(raw) {
            Ok(expr) => matched |= expr_calls_function(&expr, expected_fn),
            Err(error) => unanalyzable.push(format!(
                "primary key column {pk_name} default expression is unanalyzable: could not parse `{raw}`: {error}"
            )),
        }
    }
    (matched, unanalyzable)
}

impl ShapeMatch<'_> {
    fn not_matched() -> Self {
        Self {
            matched: false,
            captures: Vec::new(),
            unanalyzable: Vec::new(),
        }
    }
}
