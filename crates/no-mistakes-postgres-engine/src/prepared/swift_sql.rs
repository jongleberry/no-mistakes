use crate::{EmbeddedSqlCall, EmbeddedSqlOptions, EmbeddedSqlSyntaxNames};
use std::path::Path;
use tree_sitter::Parser;

mod args;
mod calls;
mod exprs;
mod literals;
mod scope;
mod syntax_names;
mod types;
mod walk;

const EXECUTORS: &[&str] = &["query", "simpleQuery", "execute"];

pub(super) fn is_executor(name: &str) -> bool {
    EXECUTORS.contains(&name)
}

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "swift")
        && profile.import_specifier == "PostgresNIO"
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
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .map_err(|error| format!("failed to load Swift grammar: {error}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "failed to parse Swift source".to_owned())?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid Swift syntax tree".to_owned());
    }
    let mut collector = walk::Collector::new(source);
    collector.run(tree.root_node());
    let syntax_names = syntax_names::collect_syntax_names(tree.root_node(), source);
    Ok((collector.into_calls(), tree, syntax_names))
}

#[cfg(test)]
mod tests;
