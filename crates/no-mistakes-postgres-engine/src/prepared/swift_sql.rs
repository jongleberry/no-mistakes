use crate::{EmbeddedSqlCall, EmbeddedSqlOptions, EmbeddedSqlSyntaxNames};
use std::path::Path;

mod args;
mod calls;
mod exprs;
mod literals;
mod mutations;
mod properties;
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
    super::parse_embedded(
        source,
        &tree_sitter_swift::LANGUAGE.into(),
        "Swift",
        |root, source| {
            let mut collector = walk::Collector::new(source);
            collector.run(root);
            let syntax_names = syntax_names::collect_syntax_names(root, source);
            (collector.state.into_calls(), syntax_names)
        },
    )
}

#[cfg(test)]
mod tests;
