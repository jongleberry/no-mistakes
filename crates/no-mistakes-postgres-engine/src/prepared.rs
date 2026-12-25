use crate::EmbeddedSqlOptions;
use std::{path::Path, sync::Arc};
mod assignment_type;
pub mod csharp_sql;
pub mod fragments;
mod literal_sql;
pub mod python_sql;
pub mod rust_sql;
pub mod sql;
pub mod swift_sql;

pub fn supports_non_ts_sql(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    rust_sql::supports(path, profile)
        || python_sql::supports(path, profile)
        || csharp_sql::supports(path, profile)
        || swift_sql::supports(path, profile)
}

#[derive(Clone, Debug)]
pub struct PreparationError {
    pub message: Arc<str>,
    pub source_kind: Option<std::io::ErrorKind>,
}
pub type Entry<T> = Result<Arc<T>, Arc<PreparationError>>;

type CollectOutput = (Vec<crate::EmbeddedSqlCall>, crate::EmbeddedSqlSyntaxNames);
type ParseOutput = (
    Vec<crate::EmbeddedSqlCall>,
    tree_sitter::Tree,
    crate::EmbeddedSqlSyntaxNames,
);

/// Shared tree-sitter parse for the C# and Swift embedded-SQL extractors: parse
/// once, reject error trees, then run the language-specific collection over the
/// root node. `label` is the language name used in error messages.
pub(crate) fn parse_embedded(
    source: &str,
    language: &tree_sitter::Language,
    label: &str,
    collect: impl FnOnce(tree_sitter::Node<'_>, &str) -> CollectOutput,
) -> Result<ParseOutput, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(language)
        .map_err(|error| format!("failed to load {label} grammar: {error}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| format!("failed to parse {label} source"))?;
    if no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()) {
        return Err(format!("incomplete or invalid {label} syntax tree"));
    }
    let (calls, syntax_names) = collect(tree.root_node(), source);
    Ok((calls, tree, syntax_names))
}

#[cfg(test)]
mod executor_inventory_tests;
