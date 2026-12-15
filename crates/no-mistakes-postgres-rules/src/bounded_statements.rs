//! Judge statement cardinality using prepared SQL facts and catalog evidence.
pub mod append;
mod arrays;
pub mod column_bounds;
pub mod complete_sets;
pub mod declared;
pub mod evaluate;
pub mod messages;
pub mod options;
pub mod verdict;
pub mod view_bounds;

pub use options::{compile_options, BodyPolicy, CompiledOptions, RuleOptions};

use no_mistakes_postgres_engine::{CatalogView, PostgresParseError, SchemaCatalog, SqlSelectFact};

pub fn bounded_view_selects(
    view: &CatalogView,
    functions: &[String],
    catalog: &SchemaCatalog,
) -> Result<Vec<SqlSelectFact>, PostgresParseError> {
    no_mistakes_postgres_engine::view_bounds::bounded_view_selects(
        view,
        functions,
        catalog,
        evaluate::bound_lookup_items,
    )
}

pub const RULE_ID: &str = "postgres-bounded-statements";

#[cfg(test)]
mod test_support;
