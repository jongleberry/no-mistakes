use crate::{EmbeddedSqlCall, EmbeddedSqlOptions, EmbeddedSqlSyntaxNames};
use std::path::Path;
use tree_sitter::Parser;

mod assignment;
mod commands;
mod expressions;
mod exprs;
mod invocations;
mod literals;
mod scope;
mod syntax_names;
mod types;
mod walk;

const EXECUTORS: &[&str] = &[
    "ExecuteReader",
    "ExecuteReaderAsync",
    "ExecuteNonQuery",
    "ExecuteNonQueryAsync",
    "ExecuteScalar",
    "ExecuteScalarAsync",
];

pub(super) fn is_executor(name: &str) -> bool {
    EXECUTORS.contains(&name)
}

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "cs")
        && profile.import_specifier == "Npgsql"
        && profile.executor_names.iter().any(|name| is_executor(name))
}

pub fn extract(source: &str) -> Result<Vec<EmbeddedSqlCall>, String> {
    extract_with_tree(source).map(|(calls, _, _)| calls)
}

pub fn extract_with_tree(
    source: &str,
) -> Result<
    (
        Vec<EmbeddedSqlCall>,
        tree_sitter::Tree,
        EmbeddedSqlSyntaxNames,
    ),
    String,
> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .map_err(|error| format!("failed to load C# grammar: {error}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "failed to parse C# source".to_owned())?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid C# syntax tree".to_owned());
    }
    let mut collector = walk::Collector::new(source);
    collector.run(tree.root_node());
    let syntax_names = syntax_names::collect_syntax_names(tree.root_node(), source);
    Ok((collector.into_calls(), tree, syntax_names))
}

#[cfg(test)]
mod tests;
