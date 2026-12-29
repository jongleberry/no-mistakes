use anyhow::{ensure, Result};
use no_mistakes_core::codebase::postgres::{embedded::ExecutorOption, TrustedSqlTag};
use no_mistakes_postgres_engine::options::LibraryFunction;
use std::collections::BTreeSet;

/// What the two lock rules hand to the shared scan.
#[derive(Default)]
pub(crate) struct LockScanInput {
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
    pub(crate) sql_include: Vec<String>,
    pub(crate) sql_include_locked: bool,
    pub(crate) import_specifier: String,
    pub(crate) executor_names: Vec<String>,
    pub(crate) extra_executor_names: Option<Vec<String>>,
    pub(crate) exclude_executor_names: Vec<String>,
    pub(crate) executor_factory_names: Vec<String>,
    pub(crate) executor_type_names: Vec<String>,
    pub(crate) executor_option_properties: Vec<String>,
    pub(crate) executor_options: Vec<ExecutorOption>,
    pub(crate) trusted_sql_tags: Vec<TrustedSqlTag>,
    pub(crate) library_functions: Vec<LibraryFunction>,
    pub(crate) helpers: Vec<String>,
}

/// A declaration that could never apply, or that says two things, is an error.
pub(super) fn validate_library_functions(
    rule_id: &str,
    import_specifier: &str,
    functions: &[LibraryFunction],
) -> Result<()> {
    ensure!(
        functions.is_empty() || !import_specifier.is_empty(),
        "{rule_id} options.libraryFunctions needs options.importSpecifier"
    );
    let mut names = BTreeSet::new();
    for function in functions {
        ensure!(
            !function.name.trim().is_empty(),
            "{rule_id} options.libraryFunctions names must be non-empty"
        );
        ensure!(
            names.insert(function.name.as_str()),
            "{rule_id} options.libraryFunctions lists `{}` twice",
            function.name
        );
    }
    Ok(())
}
