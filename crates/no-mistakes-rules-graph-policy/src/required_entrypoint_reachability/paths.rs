use no_mistakes_core::codebase::dependencies::graph::EdgeKind;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::validate_options::{globs, invalid, option};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn validate_rule(rule: &RuleDef) -> anyhow::Result<()> {
    let options: super::Options = rule.strict_rule_options()?;
    if options.source_globs.is_empty() {
        return Err(invalid(
            &rule.rule,
            option("sourceGlobs"),
            "must contain at least one entry",
        ));
    }
    if options.entrypoints.is_empty() {
        return Err(invalid(
            &rule.rule,
            option("entrypoints"),
            "must contain at least one entry",
        ));
    }
    globs(
        &rule.rule,
        "sourceGlobs",
        &options.source_globs,
        |pattern| pattern.trim_start_matches("./"),
    )
}

pub(super) fn resolve_entrypoint(root: &Path, configured: &str) -> Option<PathBuf> {
    let configured = Path::new(configured.trim_start_matches("./"));
    let path = no_mistakes_core::config::resolve(root, configured);
    let path = no_mistakes_core::codebase::ts_resolver::normalize_path(&path);
    use no_mistakes_core::codebase::ts_resolver::is_within;
    is_within(&path, root).then_some(path)
}

pub(super) fn runtime_edge_kinds() -> HashSet<EdgeKind> {
    [
        EdgeKind::Import,
        EdgeKind::DynamicImport,
        EdgeKind::Require,
        EdgeKind::WorkspaceImport,
        EdgeKind::AssetImport,
    ]
    .into_iter()
    .collect()
}

pub(super) fn require_sources<'a>(
    graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
    files: impl IntoIterator<Item = &'a PathBuf>,
) -> anyhow::Result<()> {
    let files: std::collections::BTreeSet<_> = files.into_iter().collect();
    for file in files {
        if let Some(error) = graph.parse_error(file) {
            return Err(
                no_mistakes_core::codebase::check_outcome::CheckInputFailure::source(
                    file.clone(),
                    format!(
                        "{}: required source {} could not be analyzed: {error}",
                        super::RULE_ID,
                        file.display()
                    ),
                )
                .into(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
