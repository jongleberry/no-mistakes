use crate::{EmbeddedSqlCall, EmbeddedSqlOptions, EmbeddedSqlSyntaxNames};
use std::path::Path;

mod assignment;
mod branches;
mod commands;
mod container;
mod expressions;
mod exprs;
mod fallback;
mod invocations;
mod literals;
mod parameters;
mod scope;
mod sections;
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
    let conditional = no_mistakes_csharp::analyze(source);
    let tree = no_mistakes_csharp::parse_conditional(&conditional)
        .ok_or_else(|| "failed to parse C# source".to_owned())?;
    super::collect_embedded(source, tree, "C#", |root, source| {
        let mut collector = walk::Collector::new(source);
        collector.run(root, &conditional);
        let syntax_names = syntax_names::collect_syntax_names(root, source);
        (collector.into_calls(), syntax_names)
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod branch_tests;

#[cfg(test)]
mod conditional_tests;

#[cfg(test)]
mod grammar_tests;
