use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_actions::pinned_hash::{
    build_exclude_globset, build_patterns, Options,
};
pub use no_mistakes_rules_actions::pinned_hash::RULE_ID;
use no_mistakes_rules_actions::pinned_hash::{
    check_malformed_yaml, check_parsed_yaml, ParsedYamlCheck,
};
use regex::Regex;
use std::path::{Path, PathBuf};

mod execution;
#[doc(hidden)]
pub use execution::diagnostics_with_files_and_sources;

super::borrowed_source_rule_entrypoints!();

pub fn check(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

pub(crate) use execution::check_with_files_sources_and_deferred_suppression;

fn check_file_with_sources(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    patterns: (&Regex, &Regex, &Regex),
    images: bool,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    if exclude_set.is_match(rel.as_str()) {
        return Vec::new();
    }
    let ext = path.extension().and_then(|extension| extension.to_str());
    if !matches!(ext, Some("yml" | "yaml"))
        || (!rel.starts_with(".github/workflows/")
            && !(rel.starts_with(".github/actions/")
                && (rel.ends_with("/action.yml") || rel.ends_with("/action.yaml"))))
    {
        return Vec::new();
    }
    let content = match super::source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => return vec![*finding],
    };
    check_source(path, root, patterns, images, &content, sources)
}

fn check_source(
    path: &Path,
    root: &Path,
    patterns: (&Regex, &Regex, &Regex),
    images: bool,
    content: &str,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    match sources.parse_yaml_documents_path(path) {
        Ok(_) => {
            let positional = sources.positional_yaml(path, content);
            check_parsed_yaml(ParsedYamlCheck {
                path,
                root,
                file: &file,
                doc: &positional.document,
                incomplete_line: positional.incomplete_line,
                recovery: positional.recovery.as_ref(),
                content,
                patterns,
                images,
            })
        }
        Err(error) => check_malformed_yaml(
            path,
            root,
            &file,
            content,
            patterns,
            &error.to_string(),
        ),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
